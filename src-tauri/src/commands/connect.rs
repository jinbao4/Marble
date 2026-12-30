//! Spotify Connect presence, on unless turned off in Settings, completely separate from media acquisition.
//! Protocol sources and limits: docs/connect.md.
use std::{
    collections::HashSet,
    io::Read,
    sync::{
        Arc, Mutex as StdMutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, RequestBuilder, Response, StatusCode, Version};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Mutex,
};
use uuid::Uuid;

use super::connect_command;
use crate::{
    auth::{Identity, now_ms},
    models::{Device, DeviceKind},
    playback_limit::Event,
    state::{AppState, catalog_uri},
};

const LIMIT: usize = 2 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);
/// How long sharing rests after Spotify refuses it without naming a time. Doubles up to an hour.
const REST: Duration = Duration::from_secs(5 * 60);
const LONGEST_REST: Duration = Duration::from_secs(60 * 60);
const RESOLVER: &str = "https://apresolve.spotify.com/?type=dealer-g2&type=spclient";
type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Debug)]
enum Failure {
    Network,
    Refused,
    RateLimited(Option<Instant>),
}

impl From<Failure> for Event {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Network => Self::SharingLost,
            Failure::Refused => Self::SharingRefused,
            Failure::RateLimited(_) => Self::SharingLimited,
        }
    }
}

pub(super) fn retry_after(value: Option<&str>) -> Option<Instant> {
    let value = value?;
    let delay = value
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
        .or_else(|| {
            httpdate::parse_http_date(value)
                .ok()
                .map(|date| date.duration_since(SystemTime::now()).unwrap_or_default())
        })?;
    Instant::now().checked_add(delay)
}

fn status(response: &Response) -> Result<()> {
    match response.status() {
        StatusCode::TOO_MANY_REQUESTS => Err(Failure::RateLimited(retry_after(
            response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|h| h.to_str().ok()),
        ))),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Failure::Refused),
        s if s.is_success() || s == StatusCode::SWITCHING_PROTOCOLS => Ok(()),
        _ => Err(Failure::Network),
    }
}

// Never propagate a reqwest error, URL, response body, or dealer message to the log/UI.
async fn request(builder: RequestBuilder) -> Result<Response> {
    let response = builder
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|_| Failure::Network)?;
    status(&response)?;
    Ok(response)
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playback {
    uri: String,
    position_ms: u64,
    duration_ms: u64,
    playing: bool,
    timestamp_ms: u64,
    // Client-local occurrence & completed-seek identifiers, not Spotify IDs.
    source: u64,
    seek: u64,
    /// The playlist or album it's from, or empty.
    #[serde(default)]
    context: String,
    #[serde(default)]
    shuffle: bool,
    #[serde(default)]
    repeat: bool,
    /// Another app picked Marble while the song was paused, so it may claim the account.
    #[serde(default)]
    invited: bool,
}
impl Playback {
    fn valid(&self) -> bool {
        catalog_uri(&self.uri, "spotify:track:")
            && self.uri.len() == "spotify:track:".len() + 22
            && self.duration_ms > 0
            && self.position_ms <= self.duration_ms
            && self.timestamp_ms <= now_ms().saturating_add(1000)
    }
    fn same_change(&self, other: &Self) -> bool {
        self.uri == other.uri
            && self.source == other.source
            && self.seek == other.seek
            && self.playing == other.playing
            && self.shuffle == other.shuffle
            && self.repeat == other.repeat
            && self.invited == other.invited
    }
}

// Minimal protobuf wire subset of librespot-protocol 0.8.0. The numbers below
// are schema field numbers, not guessed JSON names. Unknown fields are omitted.
fn varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 128 {
        out.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
pub(super) fn number(out: &mut Vec<u8>, field: u64, n: u64) {
    if n != 0 {
        varint(out, field << 3);
        varint(out, n);
    }
}
pub(super) fn bytes(out: &mut Vec<u8>, field: u64, value: &[u8]) {
    varint(out, field << 3 | 2);
    varint(out, value.len() as u64);
    out.extend_from_slice(value);
}
fn double(out: &mut Vec<u8>, field: u64, value: f64) {
    varint(out, field << 3 | 1);
    out.extend_from_slice(&value.to_le_bytes());
}
fn state_body(id: &str, playback: Option<&Playback>, started: u64, new_device: bool) -> Vec<u8> {
    let mut capabilities = vec![];
    number(&mut capabilities, 2, 1); // can_be_player
    number(&mut capabilities, 5, 1); // gaia_eq_connect_id
    number(&mut capabilities, 7, 1); // is_observable
    bytes(&mut capabilities, 9, b"audio/track");
    number(&mut capabilities, 10, 1); // command_acks
    number(&mut capabilities, 13, 1); // disable_volume
    number(&mut capabilities, 15, 1); // supports_playlist_v2
    number(&mut capabilities, 16, 1); // is_controllable
    number(&mut capabilities, 19, 1); // supports_transfer_command
    number(&mut capabilities, 20, 1); // supports_command_request
    number(&mut capabilities, 23, 1); // supports_gzip_pushes
    let mut info = vec![];
    number(&mut info, 1, 1); // can_play
    bytes(&mut info, 3, b"Marble");
    bytes(&mut info, 4, &capabilities);
    bytes(&mut info, 6, env!("CARGO_PKG_VERSION").as_bytes());
    number(&mut info, 7, 1); // COMPUTER
    bytes(&mut info, 9, b"3.2.6"); // spirc_version
    bytes(&mut info, 10, id.as_bytes());
    let mut player = vec![];
    if let Some(p) = playback {
        number(&mut player, 1, p.timestamp_ms);
        let context = if p.context.is_empty() {
            &p.uri
        } else {
            &p.context
        };
        bytes(&mut player, 2, context.as_bytes());
        let mut track = vec![];
        bytes(&mut track, 1, p.uri.as_bytes());
        bytes(&mut player, 7, &track);
        double(&mut player, 9, if p.playing { 1. } else { 0. });
        number(&mut player, 10, p.position_ms);
        number(&mut player, 11, p.duration_ms);
        // Connect's is_playing denotes a loaded track (also when paused).
        number(&mut player, 12, 1);
        number(&mut player, 13, (!p.playing) as u64);
        let mut options = vec![];
        number(&mut options, 1, p.shuffle as u64);
        number(&mut options, 2, p.repeat as u64);
        bytes(&mut player, 16, &options);
        number(&mut player, 25, p.position_ms);
    }
    let mut device = vec![];
    bytes(&mut device, 1, &info);
    bytes(&mut device, 2, &player);
    let mut body = vec![];
    bytes(&mut body, 2, &device);
    number(&mut body, 3, 2); // CONNECT_STATE
    number(&mut body, 4, playback.is_some() as u64);
    number(&mut body, 5, if new_device { 3 } else { 4 }); // NEW_DEVICE / PLAYER_STATE_CHANGED
    number(&mut body, 9, started);
    number(&mut body, 12, now_ms());
    body
}

fn read_varint(input: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (&b, rest) = input.split_first()?;
        *input = rest;
        if shift == 63 && b > 1 {
            return None;
        }
        value |= u64::from(b & 127) << shift;
        if b < 128 {
            return Some(value);
        }
    }
    None
}
enum Wire<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}
/// Every field up to the first damaged one.
fn wire(mut input: &[u8]) -> impl Iterator<Item = (u64, Wire<'_>)> {
    std::iter::from_fn(move || {
        if input.is_empty() {
            return None;
        }
        let key = read_varint(&mut input)?;
        let length = match key & 7 {
            0 => return Some((key >> 3, Wire::Number(read_varint(&mut input)?))),
            1 => 8,
            2 => usize::try_from(read_varint(&mut input)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (value, rest) = input.split_at_checked(length)?;
        input = rest;
        // Marble reads no fixed-size numbers. 0 is never a real field.
        Some((if key & 7 == 2 { key >> 3 } else { 0 }, Wire::Bytes(value)))
    })
}
pub(super) fn fields(input: &[u8], wanted: u64) -> Vec<&[u8]> {
    wire(input)
        .filter_map(|(n, value)| match value {
            Wire::Bytes(value) if n == wanted => Some(value),
            _ => None,
        })
        .collect()
}
pub(super) fn field(input: &[u8], wanted: u64) -> Option<&[u8]> {
    wire(input).find_map(|(n, value)| match value {
        Wire::Bytes(value) if n == wanted => Some(value),
        _ => None,
    })
}
pub(super) fn number_field(input: &[u8], wanted: u64) -> Option<u64> {
    wire(input).find_map(|(n, value)| match value {
        Wire::Number(value) if n == wanted => Some(value),
        _ => None,
    })
}

fn string(input: &[u8], tag: u64) -> Option<&str> {
    std::str::from_utf8(field(input, tag)?).ok()
}

fn cluster_device(cluster: &[u8]) -> Option<&str> {
    string(cluster, 2)
}

// Only the picker projection lives beyond this message. Never cache the raw
// cluster (it can contain account metadata, transfer data and queue contents).
struct Snapshot {
    timestamp: u64,
    rows: Vec<Device>,
    elsewhere: Option<Elsewhere>,
}
/// What another device is playing, so it can carry on here.
#[derive(Clone, Debug)]
pub(super) struct Elsewhere {
    pub device: String,
    pub uri: String,
    position_ms: u64,
    duration_ms: u64,
    seen: Instant,
}
impl Elsewhere {
    pub(super) fn position_ms(&self) -> u64 {
        let played = self.seen.elapsed().as_millis() as u64;
        let position = self.position_ms.saturating_add(played);
        // Without a length there's nothing to say how far it can have got.
        if self.duration_ms == 0 {
            self.position_ms
        } else {
            position.min(self.duration_ms)
        }
    }
}
/// PlayerState: timestamp=1, track=7, position_as_of_timestamp=10, duration=11.
/// Cluster.server_timestamp_ms (9) is the same clock, so a wrong one here doesn't matter.
fn elsewhere(cluster: &[u8], player: &[u8], device: &str) -> Option<Elsewhere> {
    let since = number_field(cluster, 9)
        .zip(number_field(player, 1))
        .map_or(0, |(now, then)| now.saturating_sub(then));
    Some(Elsewhere {
        device: device.to_owned(),
        uri: string(field(player, 7)?, 1)?.to_owned(),
        position_ms: number_field(player, 10).unwrap_or(0).saturating_add(since),
        duration_ms: number_field(player, 11).unwrap_or(0),
        seen: Instant::now(),
    })
}
fn snapshot(cluster: &[u8], local_id: &str) -> Option<Snapshot> {
    if cluster.len() > LIMIT {
        return None;
    }
    let player = field(cluster, 3).unwrap_or_default();
    let playing = number_field(player, 12) == Some(1)
        && number_field(player, 13).unwrap_or_default() == 0
        && number_field(player, 14).unwrap_or_default() == 0;
    let active = cluster_device(cluster);
    let mut seen = HashSet::from([local_id, super::discover::HERE]);
    let mut rows = vec![];
    let mut has_map = false;
    // Cluster.device (4) is a protobuf map from ID (1) to DeviceInfo (2).
    for entry in fields(cluster, 4) {
        let id = string(entry, 1)?;
        let info = field(entry, 2)?;
        has_map = true;
        let caps = field(info, 4).unwrap_or_default();
        // Require can_play and is_controllable, and honour offline, restricted,
        // hidden and local-only flags, including explicit disallow reasons.
        if !super::discover::valid_device(id)
            || !seen.insert(id)
            || number_field(info, 1) != Some(1)
            || number_field(info, 21) == Some(1)
            || field(info, 27).is_some()
            || field(info, 28).is_some()
            || [3, 12, 14]
                .iter()
                .any(|&f| number_field(caps, f) == Some(1))
            || number_field(caps, 16) != Some(1)
        {
            continue;
        }
        let kind = match number_field(info, 7).unwrap_or_default() {
            1 | 14 => DeviceKind::Computer,
            2 | 3 => DeviceKind::Phone,
            5..=7 | 9 | 10 => DeviceKind::Tv,
            102 => continue, // OBSERVER
            _ => DeviceKind::Speaker,
        };
        rows.push(Device {
            id: id.to_owned(),
            name: string(info, 3)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Spotify device")
                .to_owned(),
            kind,
            active: playing && active == Some(id),
            here: false,
        });
    }
    // Map order is unspecified. Keep an open menu stable between updates.
    rows.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    // A partial state reply without a map is not a device disappearance.
    has_map.then(|| Snapshot {
        timestamp: number_field(cluster, 1)
            .or_else(|| number_field(cluster, 9))
            .unwrap_or_default(),
        rows,
        elsewhere: active
            .filter(|id| playing && *id != local_id && super::discover::valid_device(id))
            .and_then(|id| elsewhere(cluster, player, id)),
    })
}

#[derive(Default)]
struct Directory(std::sync::Mutex<Option<Snapshot>>);
impl Directory {
    fn update(&self, cluster: &[u8], local_id: &str) -> bool {
        let Some(next) = snapshot(cluster, local_id) else {
            return false;
        };
        let Ok(mut current) = self.0.lock() else {
            return false;
        };
        if let Some(old) = current.as_ref()
            && next.timestamp != 0
            && next.timestamp < old.timestamp
        {
            return false;
        }
        let changed = current.as_ref().is_none_or(|old| old.rows != next.rows);
        *current = Some(next);
        changed
    }

    fn publish(&self, app: &AppHandle, cluster: &[u8], local_id: &str) {
        if self.update(cluster, local_id) {
            let _ = app.emit_to("main", "spotify-connect-devices", ());
        }
    }

    fn rows(&self) -> Option<Vec<Device>> {
        self.0.lock().ok()?.as_ref().map(|s| s.rows.clone())
    }

    fn elsewhere(&self) -> Option<Option<Elsewhere>> {
        self.0.lock().ok()?.as_ref().map(|s| s.elsewhere.clone())
    }
}

fn payload(message: &Value) -> Option<Vec<u8>> {
    unpack(message["payloads"].as_array()?.first()?.as_str()?)
}
fn unpack(encoded: &str) -> Option<Vec<u8>> {
    if encoded.len() > LIMIT * 2 {
        return None;
    }
    let raw = STANDARD.decode(encoded).ok()?;
    if raw.starts_with(&[0x1f, 0x8b]) {
        let mut decoded = vec![];
        flate2::read::GzDecoder::new(raw.as_slice())
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut decoded)
            .ok()?;
        (decoded.len() <= LIMIT).then_some(decoded)
    } else {
        (raw.len() <= LIMIT).then_some(raw)
    }
}

/// The command that led to the current state. Spotify wants it back with the next report.
type LastCommand = Arc<StdMutex<Option<(u64, String)>>>;

/// A request from another Spotify app on this account, and the answer it's waiting for.
fn asked(message: &Value, now_ms: u64) -> (Option<Asked>, String) {
    let asked = (|| {
        if !message["message_ident"]
            .as_str()?
            .starts_with("hm://connect-state/v1/")
        {
            return None;
        }
        let raw = unpack(message["payload"]["compressed"].as_str()?)?;
        let request: Value = serde_json::from_slice(&raw).ok()?;
        Some(Asked {
            command: connect_command::parse(&request["command"], now_ms)?,
            id: request["message_id"].as_u64().unwrap_or(0),
            by: request["sent_by_device_id"]
                .as_str()
                .unwrap_or_default()
                .into(),
        })
    })();
    let reply = serde_json::json!({
        "type": "reply",
        "key": message["key"],
        "payload": {"success": asked.is_some()},
    });
    (asked, reply.to_string())
}
struct Asked {
    command: connect_command::Command,
    id: u64,
    by: String,
}

// Use the existing reqwest client (including the user's proxy) for the HTTPS
// WebSocket upgrade. Small bounded RFC6455 implementation as no separate WS
// transport is available in the existing dependencies.
struct Dealer {
    io: reqwest::Upgraded,
    buffer: Vec<u8>,
    fragment: Option<Vec<u8>>,
}
impl Dealer {
    async fn open(http: &Client, host: &str, identity: &Identity) -> Result<Self> {
        let mut nonce = [0u8; 16];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| Failure::Network)?;
        let key = STANDARD.encode(nonce);
        let accept = STANDARD.encode(
            digest::digest(
                &digest::SHA1_FOR_LEGACY_USE_ONLY,
                format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
            )
            .as_ref(),
        );
        // Never print this URL (the protocol requires a query token).
        let response = request(
            http.get(host)
                .version(Version::HTTP_11)
                .query(&[("access_token", &identity.access_token)])
                .header("Connection", "Upgrade")
                .header("Upgrade", "websocket")
                .header("Sec-WebSocket-Version", "13")
                .header("Sec-WebSocket-Key", key),
        )
        .await?;
        if response.status() != StatusCode::SWITCHING_PROTOCOLS
            || response
                .headers()
                .get("Sec-WebSocket-Accept")
                .and_then(|v| v.to_str().ok())
                != Some(accept.as_str())
        {
            return Err(Failure::Refused);
        }
        let io = response.upgrade().await.map_err(|_| Failure::Network)?;
        Ok(Self {
            io,
            buffer: vec![],
            fragment: None,
        })
    }
    async fn write(&mut self, opcode: u8, data: &[u8]) -> Result<()> {
        let length = u16::try_from(data.len()).map_err(|_| Failure::Network)?;
        let mut mask = [0u8; 4];
        SystemRandom::new()
            .fill(&mut mask)
            .map_err(|_| Failure::Network)?;
        let mut frame = vec![0x80 | opcode];
        if length > 125 {
            frame.push(0x80 | 126);
            frame.extend(length.to_be_bytes());
        } else {
            frame.push(0x80 | length as u8);
        }
        frame.extend(mask);
        frame.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        tokio::time::timeout(TIMEOUT, self.io.write_all(&frame))
            .await
            .map_err(|_| Failure::Network)?
            .map_err(|_| Failure::Network)
    }
    // Parsing is cancellation-safe: incomplete bytes remain in self.buffer.
    async fn frame(&mut self) -> Result<(bool, u8, Vec<u8>)> {
        loop {
            let b = &self.buffer;
            if b.len() >= 2 {
                if b[0] & 0x70 != 0 || b[1] & 0x80 != 0 {
                    return Err(Failure::Network);
                }
                let (header, len) = match b[1] & 127 {
                    126 if b.len() >= 4 => (4, u16::from_be_bytes([b[2], b[3]]) as u64),
                    127 if b.len() >= 10 => (10, u64::from_be_bytes(b[2..10].try_into().unwrap())),
                    126 | 127 => (0, 0),
                    n => (2, n as u64),
                };
                if len > LIMIT as u64 {
                    return Err(Failure::Network);
                }
                if header > 0 && b.len() >= header + len as usize {
                    let fin = b[0] & 128 != 0;
                    let op = b[0] & 15;
                    if op >= 8 && (!fin || len > 125) {
                        return Err(Failure::Network);
                    }
                    let data = b[header..header + len as usize].to_vec();
                    self.buffer.drain(..header + len as usize);
                    return Ok((fin, op, data));
                }
            }
            let mut chunk = [0u8; 8192];
            let n = self
                .io
                .read(&mut chunk)
                .await
                .map_err(|_| Failure::Network)?;
            if n == 0 {
                return Err(Failure::Network);
            }
            self.buffer.extend_from_slice(&chunk[..n]);
        }
    }
    async fn message(&mut self) -> Result<Value> {
        loop {
            let (fin, op, data) = self.frame().await?;
            let complete = match op {
                8 => return Err(Failure::Network),
                9 => {
                    self.write(10, &data).await?;
                    continue;
                }
                10 => continue,
                1 if self.fragment.is_none() => {
                    if fin {
                        data
                    } else {
                        self.fragment = Some(data);
                        continue;
                    }
                }
                0 => {
                    let Some(fragment) = self.fragment.as_mut() else {
                        return Err(Failure::Network);
                    };
                    if fragment.len() + data.len() > LIMIT {
                        return Err(Failure::Network);
                    }
                    fragment.extend(data);
                    if fin {
                        self.fragment.take().unwrap()
                    } else {
                        continue;
                    }
                }
                _ => return Err(Failure::Network),
            };
            if let Ok(message) = serde_json::from_slice(&complete) {
                return Ok(message);
            }
        }
    }
    async fn connection_id(&mut self) -> Result<String> {
        tokio::time::timeout(TIMEOUT, async {
            loop {
                let message = self.message().await?;
                if message["uri"]
                    .as_str()
                    .is_some_and(|uri| uri.starts_with("hm://pusher/v1/connections/"))
                {
                    return message["headers"]["Spotify-Connection-Id"]
                        .as_str()
                        .filter(|id| !id.is_empty() && id.len() < 8192)
                        .map(str::to_owned)
                        .ok_or(Failure::Network);
                }
            }
        })
        .await
        .map_err(|_| Failure::Network)?
    }
}

// Accept only Spotify resolver hosts with matching regions before sending secrets.
fn endpoints(doc: &Value) -> Option<(String, String)> {
    for dealer in doc["dealer-g2"].as_array()? {
        let Some(region) = dealer.as_str()?.strip_suffix("-dealer.g2.spotify.com:443") else {
            continue;
        };
        if region.is_empty() || !region.bytes().all(|b| b.is_ascii_alphanumeric()) {
            continue;
        }
        let sp = format!("{region}-spclient.spotify.com:443");
        if doc["spclient"]
            .as_array()?
            .iter()
            .any(|v| v.as_str() == Some(&sp))
        {
            return Some((
                format!("https://{region}-dealer.g2.spotify.com:443/"),
                format!("https://{sp}"),
            ));
        }
    }
    None
}

struct Session {
    id: String,
    identity: Identity,
    http: Client,
    url: String,
    connection: String,
    last: Option<Playback>,
    started: u64,
    active: Arc<AtomicBool>,
    claiming: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
    asked: LastCommand,
    directory: Arc<Directory>,
    listener: tokio::task::JoinHandle<()>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.listener.abort();
    }
}
impl Session {
    fn body(&self, playback: Option<&Playback>) -> Vec<u8> {
        let mut body = state_body(&self.id, playback, self.started, false);
        if let Some((id, by)) = self.asked.lock().ok().and_then(|asked| asked.clone()) {
            bytes(&mut body, 7, by.as_bytes()); // last_command_sent_by_device_id
            number(&mut body, 8, id); // last_command_message_id
        }
        body
    }
    /// Spotify tells other apps when a song pauses, but not when a device goes away.
    /// Without this, Discord shows the song until it would have ended.
    async fn stop(&mut self) -> Result<()> {
        // After a takeover the account belongs to the other device, so say nothing.
        let ours = self.claiming.swap(false, Ordering::SeqCst);
        self.active.store(false, Ordering::SeqCst);
        let Some(mut last) = self.last.take().filter(|last| ours && last.playing) else {
            self.started = 0;
            return Ok(());
        };
        let now = now_ms();
        let played = now.saturating_sub(last.timestamp_ms);
        last.position_ms = last
            .position_ms
            .saturating_add(played)
            .min(last.duration_ms);
        last.timestamp_ms = now;
        last.playing = false;
        let body = self.body(Some(&last));
        self.started = 0;
        put(
            &self.http,
            &self.identity,
            &self.url,
            &self.connection,
            body,
        )
        .await
        .map(|_| ())
    }
    /// Nothing is playing any more, but the device stays registered for the next song.
    async fn leave(&mut self) -> Result<()> {
        self.stop().await?;
        request(
            authenticated(
                self.http.put(format!("{}/inactive?notify=false", self.url)),
                &self.identity,
            )
            .header("X-Spotify-Connection-Id", &self.connection),
        )
        .await
        .map(|_| ())
    }
}
/// What the web player sends to control another device.
pub(super) enum Order {
    Play {
        uris: Vec<String>,
        position_ms: u64,
    },
    Pause,
    /// Carry on there with whatever the account is playing.
    Transfer,
}
impl Order {
    fn wire(&self) -> (&'static str, Value) {
        let id = Uuid::new_v4().simple().to_string();
        let command = |endpoint: &str| serde_json::json!({"endpoint": endpoint, "logging_params": {"command_id": id}});
        let command = match self {
            Self::Transfer => {
                let body = serde_json::json!({
                    "transfer_options": {"restore_paused": "resume"}, "command_id": id,
                });
                return ("connect/transfer", body);
            }
            Self::Pause => command("pause"),
            Self::Play { uris, position_ms } => {
                let tracks: Vec<_> = uris
                    .iter()
                    .map(|uri| serde_json::json!({"uri": uri}))
                    .collect();
                let mut play = command("play");
                play["context"] = serde_json::json!({
                    "uri": "spotify:internal:harmony-play-tracks", "metadata": {},
                    "pages": [{"tracks": tracks}],
                });
                play["options"] =
                    serde_json::json!({"skip_to": {"track_index": 0}, "seek_to": position_ms});
                play
            }
        };
        ("player/command", serde_json::json!({"command": command}))
    }
}
#[derive(Debug, PartialEq)]
pub(super) enum Sent {
    Done,
    /// Spotify said no, so nothing happened.
    Refused,
    RateLimited(Option<Instant>),
    /// No clear answer. It may have happened, so it isn't sent again.
    Unknown,
}
fn authenticated(builder: RequestBuilder, identity: &Identity) -> RequestBuilder {
    builder
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
}
async fn put(
    http: &Client,
    identity: &Identity,
    url: &str,
    conn: &str,
    body: Vec<u8>,
) -> Result<Vec<u8>> {
    let response = request(
        authenticated(http.put(url), identity)
            .header("X-Spotify-Connection-Id", conn)
            .header("Content-Type", "application/x-protobuf")
            .header("Accept", "application/x-protobuf")
            .body(body),
    )
    .await?;
    response
        .bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|_| Failure::Network)
}
fn is_takeover(active: &AtomicBool, claiming: &AtomicBool, id: &str, new_id: &str) -> bool {
    if !claiming.load(Ordering::SeqCst) {
        return false;
    }
    if new_id == id {
        active.store(true, Ordering::SeqCst);
        false
    } else if !new_id.is_empty() && active.swap(false, Ordering::SeqCst) {
        claiming.store(false, Ordering::SeqCst);
        true
    } else {
        false
    }
}
async fn listen(
    mut dealer: Dealer,
    app: AppHandle,
    id: String,
    active: Arc<AtomicBool>,
    claiming: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
    last: LastCommand,
    directory: Arc<Directory>,
) {
    let mut interval = tokio::time::interval_at(
        tokio::time::Instant::now() + Duration::from_secs(30),
        Duration::from_secs(30),
    );
    let mut last_pong = Instant::now();
    loop {
        tokio::select! {
            _ = interval.tick() => {
                if last_pong.elapsed() > Duration::from_secs(65) || dealer.write(1, br#"{"type":"ping"}"#).await.is_err() { break; }
            }
            message = dealer.message() => {
                let Ok(message) = message else { break; };
                if message["type"] == "pong" { last_pong = Instant::now(); }
                if message["type"] == "request" {
                    let (asked, reply) = asked(&message, now_ms());
                    if let Some(asked) = asked {
                        if let Ok(mut last) = last.lock() { *last = Some((asked.id, asked.by)); }
                        let _ = app.emit_to("main", "spotify-connect-command", asked.command);
                    }
                    if dealer.write(1, reply.as_bytes()).await.is_err() { break; }
                }
                if message["type"] == "message" && message["uri"].as_str().is_some_and(|uri| uri.starts_with("hm://connect-state/v1/cluster")) {
                    if let Some(raw) = payload(&message)
                        && let Some(cluster) = field(&raw, 1)
                    {
                        if let Some(new_id) = cluster_device(cluster)
                            && is_takeover(&active, &claiming, &id, new_id)
                        { let _ = app.emit_to("main", "spotify-connect-takeover", ()); }
                        directory.publish(&app, cluster, &id);
                    }
                }
            }
        }
    }
    alive.store(false, Ordering::SeqCst);
    let _ = app.emit_to("main", "spotify-connect-lost", ());
}

#[derive(Default)]
struct RateLimit {
    cooldown: Option<Instant>,
    refusals: u32,
}
impl RateLimit {
    fn can_send(&self) -> bool {
        self.cooldown.is_none_or(|t| Instant::now() >= t)
    }
    fn failed(&mut self, failure: Failure) {
        match failure {
            Failure::RateLimited(Some(until)) => self.cooldown = Some(until),
            Failure::RateLimited(None) | Failure::Refused => {
                let rest = (REST * 2u32.pow(self.refusals.min(4))).min(LONGEST_REST);
                self.refusals += 1;
                self.cooldown = Some(Instant::now() + rest);
            }
            Failure::Network => {}
        }
    }
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    // Last real audio snapshot, even if a request was skipped or failed.
    observed: Option<Playback>,
    rate: RateLimit,
    /// Whether this run has registered, or tried to, since sharing was turned on.
    tried: bool,
}
#[derive(Debug, PartialEq, Eq)]
enum UpdateAction {
    Ignore,
    Register,
    Report,
}
pub struct Reporter {
    inner: Mutex<Inner>,
    verify_rate: Mutex<RateLimit>,
    id: String,
    latest: AtomicU64,
    epoch: AtomicU64,
    quitting: AtomicBool,
}
impl Default for Reporter {
    fn default() -> Self {
        let id = format!(
            "{}{}",
            Uuid::new_v4().simple(),
            &Uuid::new_v4().simple().to_string()[..8]
        );
        Self {
            inner: Mutex::new(Inner::default()),
            verify_rate: Mutex::new(RateLimit::default()),
            id,
            latest: AtomicU64::new(0),
            epoch: AtomicU64::new(0),
            quitting: AtomicBool::new(false),
        }
    }
}
impl Inner {
    fn connected(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.alive.load(Ordering::SeqCst))
    }
    fn live(&self, identity: &Identity) -> Option<&Session> {
        self.session
            .as_ref()
            .filter(|s| &s.identity == identity && s.alive.load(Ordering::SeqCst))
    }
    fn allowed(&self) -> bool {
        self.rate.can_send()
    }
    /// A connection that couldn't take a report is given up, so the next try starts a new one.
    fn failed(&mut self, failure: Failure) {
        if let Some(session) = &self.session {
            session.alive.store(false, Ordering::SeqCst);
            session.listener.abort();
        }
        self.rate.failed(failure);
    }
    /// Saying goodbye often fails because that sign-in has just ended, which says nothing about
    /// the next one. Only a rate limit carries over.
    fn goodbye_failed(&mut self, failure: Failure) {
        if matches!(failure, Failure::RateLimited(_)) {
            self.rate.failed(failure);
        }
    }
    fn action(&mut self, playback: Option<&Playback>, reconnect: bool) -> UpdateAction {
        let real_play = playback.is_some_and(|p| {
            p.playing
                && self.observed.as_ref().is_none_or(|last| {
                    !last.playing || last.uri != p.uri || last.source != p.source
                })
        });
        // Consume the event even during a cooldown. A later seek or duplicate
        // must not turn a suppressed play into another registration attempt.
        self.observed = playback.cloned();
        if !self.allowed() {
            UpdateAction::Ignore
        } else if self.connected() {
            UpdateAction::Report
        } else if real_play || reconnect || !self.tried {
            // Without a song it still registers once, so other apps can pick Marble.
            self.tried = true;
            // Reuse the same device ID. Keep any dead session for quit/sign-out
            // cleanup until a new registration succeeds; never reconnect in a loop.
            UpdateAction::Register
        } else {
            UpdateAction::Ignore
        }
    }
    async fn remove(&mut self) {
        self.observed = None;
        self.tried = false;
        if let Some(mut session) = self.session.take() {
            session.listener.abort();
            if self.rate.can_send()
                && let Err(e) = session.stop().await
            {
                self.goodbye_failed(e);
            }
            if self.rate.can_send() {
                if let Err(e) = request(authenticated(
                    session.http.delete(&session.url),
                    &session.identity,
                ))
                .await
                {
                    self.goodbye_failed(e);
                }
            }
        }
    }
}
impl Reporter {
    pub fn device_id(&self) -> &str {
        &self.id
    }

    pub(super) async fn live_devices(&self, identity: &Identity) -> Option<Vec<Device>> {
        let inner = self.inner.lock().await;
        inner.live(identity)?.directory.rows()
    }

    /// None when there's no live connection to ask.
    pub(super) async fn elsewhere(&self, identity: &Identity) -> Option<Option<Elsewhere>> {
        let inner = self.inner.lock().await;
        inner.live(identity)?.directory.elsewhere()
    }

    /// Asks Spotify to pass something on to another device, once. None when there's no live
    /// connection. Song reports carry on meanwhile, and a refusal here doesn't stop them.
    pub(super) async fn send(
        &self,
        identity: &Identity,
        order: &Order,
        device: &str,
    ) -> Option<Sent> {
        let request = {
            let inner = self.inner.lock().await;
            let session = inner.live(identity)?;
            let base = session
                .url
                .strip_suffix(&format!("/devices/{}", session.id))?;
            let (path, body) = order.wire();
            authenticated(
                session
                    .http
                    .post(format!("{base}/{path}/from/{}/to/{device}", session.id)),
                identity,
            )
            .header("X-Spotify-Connection-Id", &session.connection)
            .json(&body)
        };
        let Ok(response) = request.timeout(TIMEOUT).send().await else {
            return Some(Sent::Unknown);
        };
        Some(match response.status() {
            s if s.is_success() => Sent::Done,
            StatusCode::TOO_MANY_REQUESTS => match status(&response) {
                Err(Failure::RateLimited(until)) => Sent::RateLimited(until),
                _ => Sent::RateLimited(None),
            },
            s if s.is_client_error() => Sent::Refused,
            _ => Sent::Unknown,
        })
    }

    pub async fn shutdown(&self, quit: bool) {
        if quit {
            self.quitting.store(true, Ordering::SeqCst);
        }
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.inner.lock().await.remove().await;
    }
    pub fn is_quitting(&self) -> bool {
        self.quitting.load(Ordering::SeqCst)
    }

    async fn update(
        &self,
        app: &AppHandle,
        state: &AppState,
        sequence: u64,
        enabled: bool,
        reconnect: bool,
        playback: Option<Playback>,
    ) -> bool {
        if sequence == 0
            || self.latest.fetch_max(sequence, Ordering::SeqCst) >= sequence
            || self.is_quitting()
        {
            return true;
        }
        let epoch = self.epoch.load(Ordering::SeqCst);
        let current = || {
            self.latest.load(Ordering::SeqCst) == sequence
                && self.epoch.load(Ordering::SeqCst) == epoch
                && !self.is_quitting()
        };
        let mut inner = self.inner.lock().await;
        if !current() {
            return true;
        }
        let Ok(identity) = state.identity() else {
            inner.remove().await;
            return true;
        };
        if !enabled {
            inner.remove().await;
            return true;
        }
        if inner
            .session
            .as_ref()
            .is_some_and(|s| s.identity != identity)
        {
            inner.remove().await;
        }
        if !current() {
            return true;
        }
        let playback = playback.filter(Playback::valid);
        let action = inner.action(playback.as_ref(), reconnect);
        if action == UpdateAction::Ignore {
            return inner.connected();
        }
        if action == UpdateAction::Register {
            let Ok(http) = state.http() else {
                return false;
            };
            let setup = async {
                let doc: Value = request(http.get(RESOLVER))
                    .await?
                    .json()
                    .await
                    .map_err(|_| Failure::Network)?;
                if !current() {
                    return Err(Failure::Network);
                }
                let (dealer_host, spclient) = endpoints(&doc).ok_or(Failure::Network)?;
                let mut dealer = Dealer::open(&http, &dealer_host, &identity).await?;
                let connection = dealer.connection_id().await?;
                if !current() {
                    return Err(Failure::Network);
                }
                let url = format!("{spclient}/connect-state/v1/devices/{}", self.id);
                let initial = put(
                    &http,
                    &identity,
                    &url,
                    &connection,
                    state_body(&self.id, None, 0, true),
                )
                .await?;
                let directory = Arc::new(Directory::default());
                directory.publish(app, &initial, &self.id);
                let active = Arc::new(AtomicBool::new(false));
                let claiming = Arc::new(AtomicBool::new(false));
                let alive = Arc::new(AtomicBool::new(true));
                let asked = LastCommand::default();
                let listener = tokio::spawn(listen(
                    dealer,
                    app.clone(),
                    self.id.clone(),
                    active.clone(),
                    claiming.clone(),
                    alive.clone(),
                    asked.clone(),
                    directory.clone(),
                ));
                Ok(Session {
                    id: self.id.clone(),
                    identity,
                    http,
                    url,
                    connection,
                    last: None,
                    started: 0,
                    active,
                    claiming,
                    alive,
                    asked,
                    directory,
                    listener,
                })
            }
            .await;
            match setup {
                Ok(session) => {
                    state.playback_limit.event(Event::SharingOn);
                    inner.session = Some(session);
                }
                Err(e) => {
                    state.playback_limit.event(e.into());
                    inner.failed(e);
                    return false;
                }
            }
        }
        if !current() {
            return true;
        }
        let session = inner.session.as_mut().unwrap();
        if playback
            .as_ref()
            .zip(session.last.as_ref())
            .is_some_and(|(a, b)| a.same_change(b))
        {
            return true;
        }
        let result = if let Some(p) = playback {
            // A paused selection is never a new play. After a takeover, ignore
            // the resulting pause instead of claiming the account back.
            if !p.playing
                && !p.invited
                && (!session.claiming.load(Ordering::SeqCst)
                    || session
                        .last
                        .as_ref()
                        .is_none_or(|last| last.source != p.source || last.uri != p.uri))
            {
                session.last = Some(p);
                return true;
            }
            if p.playing {
                // Do not let a queued seek/time change take the account back
                // before the takeover pause event reaches the audio element.
                if !session.claiming.load(Ordering::SeqCst)
                    && session.last.as_ref().is_some_and(|last| {
                        last.playing && last.uri == p.uri && last.source == p.source
                    })
                {
                    session.last = Some(p);
                    return true;
                }
            }
            if p.playing || p.invited {
                session.claiming.store(true, Ordering::SeqCst);
            }
            if session.started == 0 || (p.playing && !session.active.load(Ordering::SeqCst)) {
                session.started = p.timestamp_ms;
            }
            let body = session.body(Some(&p));
            session.last = Some(p);
            match put(
                &session.http,
                &session.identity,
                &session.url,
                &session.connection,
                body,
            )
            .await
            {
                Ok(body) => {
                    session.directory.publish(app, &body, &self.id);
                    if let Some(id) = cluster_device(&body)
                        && is_takeover(&session.active, &session.claiming, &self.id, id)
                    {
                        let _ = app.emit_to("main", "spotify-connect-takeover", ());
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
        } else if session.last.is_some() {
            session.leave().await
        } else {
            Ok(())
        };
        match result {
            Ok(()) => inner.rate.refusals = 0,
            Err(e) => {
                state.playback_limit.event(e.into());
                inner.failed(e);
            }
        }
        inner.connected()
    }
}

/// Whether Marble is still connected, so the window knows when to try again.
#[tauri::command]
pub async fn connect_update(
    app: AppHandle,
    state: State<'_, AppState>,
    sequence: u64,
    enabled: bool,
    reconnect: bool,
    playback: Option<Playback>,
) -> crate::error::Result<bool> {
    Ok(state
        .connect
        .update(&app, &state, sequence, enabled, reconnect, playback)
        .await)
}

/// Manual diagnostic only, for an authenticated developer build. Never polls.
#[tauri::command]
pub async fn connect_verify(state: State<'_, AppState>) -> crate::error::Result<Value> {
    use crate::error::Error;
    if !cfg!(debug_assertions) {
        return Err(Error::InvalidInput(
            "Connect verification is only available in development.",
        ));
    }
    // The public Web API and the Connect service have independent cooldowns.
    // Do not hold the reporter mutex while performing this diagnostic request.
    let mut rate = state.connect.verify_rate.lock().await;
    if !rate.can_send() {
        return Err(Error::Network(
            "Spotify requested a wait before another playback verification.".into(),
        ));
    }
    let identity = state.identity()?;
    let response = match request(authenticated(
        state.http()?.get("https://api.spotify.com/v1/me/player"),
        &identity,
    ))
    .await
    {
        Ok(response) => response,
        Err(e) => {
            rate.failed(e);
            return Err(Error::Network(
                "Spotify did not return playback state.".into(),
            ));
        }
    };
    if response.status() == StatusCode::NO_CONTENT {
        return Ok(Value::Null);
    }
    let doc: Value = response
        .json()
        .await
        .map_err(|_| Error::Network("Spotify did not return playback state.".into()))?;
    Ok(serde_json::json!({
        "device": doc["device"]["name"].as_str(),
        "isMarble": doc["device"]["id"].as_str() == Some(state.connect.device_id()),
        "track": doc["item"]["uri"].as_str(),
        "isPlaying": doc["is_playing"].as_bool(),
        "progressMs": doc["progress_ms"].as_u64(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::{BodyExt, Full};
    use hyper::{body::Bytes, server::conn::http1, service::service_fn};
    use hyper_util::rt::TokioIo;

    fn sample() -> Playback {
        Playback {
            uri: "spotify:track:1234567890123456789012".into(),
            position_ms: 12345,
            duration_ms: 180000,
            playing: true,
            timestamp_ms: now_ms(),
            source: 1,
            seek: 0,
            context: String::new(),
            shuffle: false,
            repeat: false,
            invited: false,
        }
    }
    fn identity() -> Identity {
        Identity {
            access_token: "test-token".into(),
            client_token: "test-client".into(),
            expires_at_ms: None,
            expiry_source: crate::auth::ExpirySource::SessionOnly,
            anonymous: false,
        }
    }
    #[test]
    fn state_is_real_track_and_device() {
        let p = sample();
        let reg = state_body("device", None, 0, true);
        let device = field(&reg, 2).unwrap();
        let info = field(device, 1).unwrap();
        assert_eq!(field(info, 3), Some(b"Marble".as_slice()));
        assert_eq!(field(info, 10), Some(b"device".as_slice()));
        assert_eq!(field(device, 2), Some(b"".as_slice()));
        let body = state_body("device", Some(&p), p.timestamp_ms, false);
        let player = field(field(&body, 2).unwrap(), 2).unwrap();
        assert_eq!(field(field(player, 7).unwrap(), 1), Some(p.uri.as_bytes()));
        // Wire tags: position_as_of_timestamp=10, duration=11.
        let mut expected = vec![];
        number(&mut expected, 10, p.position_ms);
        number(&mut expected, 11, p.duration_ms);
        assert!(player.windows(expected.len()).any(|w| w == expected));
        let mut pause = p.clone();
        pause.playing = false;
        assert!(!p.same_change(&pause));
        let mut tick = p.clone();
        tick.position_ms += 1000;
        assert!(p.same_change(&tick));
        tick.seek += 1;
        assert!(!p.same_change(&tick));
        let mut local = p;
        local.uri = "file:///music.mp3".into();
        assert!(!local.valid());
    }
    #[test]
    fn requests_from_other_apps_are_read_and_answered() {
        let request = serde_json::json!({"message_id":7,"sent_by_device_id":"web","command":{"endpoint":"pause"}});
        let message = |ident: &str, body: &Value| {
            serde_json::json!({"type":"request","key":"k","message_ident":ident,
            "payload":{"compressed":STANDARD.encode(body.to_string())}})
        };
        let (got, reply) = asked(
            &message("hm://connect-state/v1/player/command", &request),
            0,
        );
        let got = got.unwrap();
        assert_eq!(got.command, connect_command::Command::Pause);
        assert_eq!((got.id, got.by.as_str()), (7, "web"));
        assert_eq!(
            reply,
            r#"{"key":"k","payload":{"success":true},"type":"reply"}"#
        );
        let (got, reply) = asked(&message("hm://elsewhere", &request), 0);
        assert!(got.is_none() && reply.contains(r#""success":false"#));
    }
    #[test]
    fn registers_once_without_a_song_and_again_when_asked() {
        let mut inner = Inner::default();
        assert_eq!(inner.action(None, false), UpdateAction::Register);
        assert_eq!(inner.action(None, false), UpdateAction::Ignore);
        assert_eq!(inner.action(None, true), UpdateAction::Register);
        inner.failed(Failure::Refused);
        assert_eq!(inner.action(None, true), UpdateAction::Ignore);
    }
    #[test]
    fn takeover_requires_our_active_device_and_fires_once() {
        let active = AtomicBool::new(false);
        let claiming = AtomicBool::new(true);
        assert!(!is_takeover(&active, &claiming, "marble", "other"));
        assert!(!is_takeover(&active, &claiming, "marble", "marble"));
        assert!(is_takeover(&active, &claiming, "marble", "other"));
        assert!(!is_takeover(&active, &claiming, "marble", "other"));
        assert!(!is_takeover(&active, &claiming, "marble", "marble"));
        assert!(!active.load(Ordering::SeqCst));
    }
    #[test]
    fn endpoints_and_retry_after_are_validated() {
        assert!(endpoints(&serde_json::json!({"dealer-g2":["evil.example:443"],"spclient":["evil.example:443"]})).is_none());
        assert_eq!(
            endpoints(
                &serde_json::json!({"dealer-g2":["gew4-dealer.g2.spotify.com:443"],
            "spclient":["guc3-spclient.spotify.com:443","gew4-spclient.spotify.com:443"]})
            )
            .unwrap()
            .1,
            "https://gew4-spclient.spotify.com:443"
        );
        assert!(retry_after(Some("37")).unwrap() >= Instant::now() + Duration::from_secs(36));
        assert!(retry_after(Some("nonsense")).is_none());
        let mut inner = Inner::default();
        inner.failed(Failure::RateLimited(retry_after(Some("30"))));
        assert!(!inner.allowed());
        inner.failed(Failure::RateLimited(None));
        assert!(!inner.allowed());
    }

    fn test_session(p: &Playback, alive: Arc<AtomicBool>) -> Session {
        Session {
            id: "test".into(),
            identity: identity(),
            http: Client::new(),
            url: "https://example.invalid/connect-state/v1/devices/test".into(),
            connection: "fake-connection".into(),
            last: Some(p.clone()),
            started: p.timestamp_ms,
            active: Arc::new(AtomicBool::new(true)),
            claiming: Arc::new(AtomicBool::new(true)),
            alive,
            asked: LastCommand::default(),
            directory: Arc::default(),
            listener: tokio::spawn(std::future::pending()),
        }
    }

    fn cluster_with_phone(local_id: &str, timestamp: u64, paused: bool) -> Vec<u8> {
        let mut cluster = vec![];
        number(&mut cluster, 1, timestamp);
        bytes(&mut cluster, 2, b"phone");
        let mut player = vec![];
        number(&mut player, 12, 1);
        number(&mut player, 13, paused as u64);
        bytes(&mut cluster, 3, &player);
        for id in [
            local_id,
            "phone",
            "phone",
            "bad/id",
            "offline",
            "hidden",
            "restricted",
            "readonly",
        ] {
            let mut entry = vec![];
            bytes(&mut entry, 1, id.as_bytes());
            let mut caps = vec![];
            number(&mut caps, 12, (id == "hidden") as u64);
            number(&mut caps, 16, (id != "readonly") as u64);
            let mut info = vec![];
            number(&mut info, 1, 1);
            bytes(&mut info, 3, b"Phone");
            bytes(&mut info, 4, &caps);
            number(&mut info, 7, 3);
            number(&mut info, 21, (id == "offline") as u64);
            if id == "restricted" {
                bytes(&mut info, 28, b"restricted");
            }
            bytes(&mut entry, 2, &info);
            bytes(&mut cluster, 4, &entry);
        }
        cluster
    }

    #[test]
    fn device_pushes_deduplicate_filter_and_do_not_revert_newer_state() {
        let dir = Directory::default();
        let first = cluster_with_phone("here", 1, false);
        let mut update = vec![];
        bytes(&mut update, 1, &first);
        let message = serde_json::json!({"payloads":[STANDARD.encode(update)]});
        let raw = payload(&message).unwrap();
        assert!(dir.update(field(&raw, 1).unwrap(), "here"));
        let rows = dir.rows().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].id.as_str(), rows[0].name.as_str()),
            ("phone", "Phone")
        );
        assert!(rows[0].active && !rows[0].here);
        assert_eq!(rows[0].kind, DeviceKind::Phone);
        assert!(!dir.update(&first, "here"));
        assert!(dir.update(&cluster_with_phone("here", 2, true), "here"));
        assert!(!dir.update(&first, "here"));
        assert!(!dir.update(&[0x22, 0xFF], "here"));
        assert!(!dir.update(&[8, 3], "here"));
        assert!(!dir.rows().unwrap()[0].active);
        let mut local_only = vec![];
        bytes(&mut local_only, 4, field(&first, 4).unwrap());
        assert!(dir.update(&local_only, "here"));
        assert!(dir.rows().unwrap().is_empty());
    }

    #[tokio::test]
    async fn opening_play_on_uses_a_live_account_snapshot_without_a_web_api_call() {
        use crate::commands::discover::device_menu;
        let state = AppState::new(None, None);
        assert!(state.session().unwrap().signed_in(identity()));
        let alive = Arc::new(AtomicBool::new(true));
        let session = test_session(&sample(), alive.clone());
        let id = state.connect.device_id();
        session
            .directory
            .update(&cluster_with_phone(id, 1, false), id);
        state.connect.inner.lock().await.session = Some(session);
        // No usable URL. Either HTTP lookup would fail the test.
        let menu = device_menu(&state, false, false, "invalid")
            .await
            .unwrap()
            .unwrap();
        let doc = serde_json::to_value(menu).unwrap();
        assert_eq!(doc["devices"].as_array().unwrap().len(), 2);
        assert_eq!(doc["devices"][0]["here"], true);
        assert_eq!(doc["devices"][1]["active"], true);
        let menu = device_menu(&state, true, true, "invalid")
            .await
            .unwrap()
            .unwrap();
        let doc = serde_json::to_value(menu).unwrap();
        assert_eq!(doc["devices"][0]["active"], true);
        assert_eq!(doc["devices"][1]["active"], false);
        let mut other = identity();
        other.access_token = "different-test-account".into();
        assert!(state.connect.live_devices(&other).await.is_none());
        alive.store(false, Ordering::SeqCst);
        assert!(
            device_menu(&state, false, true, "invalid")
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn dead_dealer_registers_once_on_next_real_play_not_seek_or_tick() {
        let mut inner = Inner::default();
        let p = sample();
        assert_eq!(inner.action(Some(&p), false), UpdateAction::Register);
        let alive = Arc::new(AtomicBool::new(true));
        inner.session = Some(test_session(&p, alive.clone()));
        assert_eq!(inner.action(Some(&p), false), UpdateAction::Report);
        alive.store(false, Ordering::SeqCst);
        let mut seek = p.clone();
        seek.seek += 1;
        seek.position_ms += 1000;
        assert_eq!(inner.action(Some(&seek), false), UpdateAction::Ignore);
        assert_eq!(inner.action(Some(&seek), false), UpdateAction::Ignore);
        let mut pause = seek.clone();
        pause.playing = false;
        assert_eq!(inner.action(Some(&pause), false), UpdateAction::Ignore);
        assert_eq!(inner.action(Some(&seek), false), UpdateAction::Register);
        // Even if that attempted registration failed, don't retry the same play.
        inner.failed(Failure::Network);
        assert_eq!(inner.action(Some(&seek), false), UpdateAction::Ignore);
        assert!(inner.session.is_some()); // Still available for cleanup.
        assert!(inner.allowed());
        let mut next = seek;
        next.source += 1;
        assert_eq!(inner.action(Some(&next), false), UpdateAction::Register);
    }

    #[test]
    fn reconnect_waits_for_retry_after_and_a_new_play() {
        let mut inner = Inner::default();
        let p = sample();
        assert_eq!(inner.action(Some(&p), false), UpdateAction::Register);
        inner.failed(Failure::RateLimited(Some(
            Instant::now() + Duration::from_secs(30),
        )));
        let mut next = p;
        next.source += 1;
        assert_eq!(inner.action(Some(&next), false), UpdateAction::Ignore);
        inner.rate.cooldown = Some(Instant::now()); // Cooldown expired; no timer retry.
        next.seek += 1;
        assert_eq!(inner.action(Some(&next), false), UpdateAction::Ignore);
        assert_eq!(inner.action(None, false), UpdateAction::Ignore);
        assert_eq!(inner.action(Some(&next), false), UpdateAction::Register);
        inner.failed(Failure::Refused);
        next.source += 1;
        assert_eq!(inner.action(Some(&next), false), UpdateAction::Ignore);
        assert_eq!(inner.action(Some(&next), true), UpdateAction::Ignore);
        // A refusal used to switch sharing off until Marble was restarted.
        inner.rate.cooldown = Some(Instant::now());
        assert_eq!(inner.action(Some(&next), true), UpdateAction::Register);
    }

    #[tokio::test]
    async fn a_sign_in_that_ran_out_does_not_stop_the_next_one_from_sharing() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = server.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = server.accept().await {
                let mut request = [0; 4096];
                let _ = stream.read(&mut request).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                    .await;
            }
        });
        let p = sample();
        let mut session = test_session(&p, Arc::new(AtomicBool::new(true)));
        session.http = Client::builder().no_proxy().build().unwrap();
        session.url = format!("http://{address}/connect-state/v1/devices/test-device");
        let mut inner = Inner {
            session: Some(session),
            ..Default::default()
        };
        inner.remove().await;
        assert!(inner.session.is_none());
        assert_eq!(inner.action(Some(&p), false), UpdateAction::Register);
    }

    #[tokio::test]
    async fn a_failed_report_starts_over_and_refusals_rest_longer_each_time() {
        let p = sample();
        let mut inner = Inner {
            session: Some(test_session(&p, Arc::new(AtomicBool::new(true)))),
            ..Default::default()
        };
        assert_eq!(inner.action(Some(&p), false), UpdateAction::Report);
        inner.failed(Failure::Network);
        assert!(!inner.connected());
        assert_eq!(inner.action(Some(&p), true), UpdateAction::Register);
        let mut rest = || {
            inner.rate.failed(Failure::RateLimited(None));
            inner.rate.cooldown.unwrap() - Instant::now()
        };
        let waits: Vec<_> = (0..7).map(|_| rest().as_secs().div_ceil(60)).collect();
        assert_eq!(waits, [5, 10, 20, 40, 60, 60, 60]);
    }

    #[tokio::test]
    async fn verification_and_connect_have_independent_cooldowns_and_locks() {
        let reporter = Reporter::default();
        let mut inner = reporter.inner.lock().await;
        let mut verify = reporter.verify_rate.try_lock().unwrap();
        verify.failed(Failure::RateLimited(Some(
            Instant::now() + Duration::from_secs(30),
        )));
        assert!(!verify.can_send());
        assert!(inner.allowed());
        assert_eq!(inner.action(Some(&sample()), false), UpdateAction::Register);
        verify.cooldown = Some(Instant::now());
        inner.failed(Failure::RateLimited(None));
        assert!(!inner.allowed());
        assert!(verify.can_send());
        // Missing Retry-After also affects only the service that returned it.
        let mut fresh = Inner::default();
        verify.failed(Failure::RateLimited(None));
        assert!(!verify.can_send());
        assert_eq!(fresh.action(Some(&sample()), false), UpdateAction::Register);
    }

    /// Answers every request with `status`, and keeps what was asked.
    async fn control_server(
        status: Arc<std::sync::atomic::AtomicU16>,
    ) -> (String, Arc<StdMutex<Vec<(String, Value)>>>) {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", socket.local_addr().unwrap());
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let records = seen.clone();
        tokio::spawn(async move {
            loop {
                let (stream, _) = socket.accept().await.unwrap();
                let (records, status) = (records.clone(), status.clone());
                tokio::spawn(async move {
                    let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                        let (records, status) = (records.clone(), status.clone());
                        async move {
                            assert_eq!(req.method(), hyper::Method::POST);
                            assert_eq!(req.headers()["authorization"], "Bearer test-token");
                            assert_eq!(req.headers()["client-token"], "test-client");
                            assert_eq!(req.headers()["x-spotify-connection-id"], "fake-connection");
                            let path = req.uri().to_string();
                            let body = req.into_body().collect().await.unwrap().to_bytes();
                            let body = serde_json::from_slice(&body).unwrap();
                            records.lock().unwrap().push((path, body));
                            let mut answer = hyper::Response::new(Full::new(Bytes::from("{}")));
                            *answer.status_mut() =
                                StatusCode::from_u16(status.load(Ordering::SeqCst)).unwrap();
                            Ok::<_, std::convert::Infallible>(answer)
                        }
                    });
                    let _ = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        (base, seen)
    }

    #[tokio::test]
    async fn play_on_moves_music_over_the_live_connection() {
        use crate::commands::discover::{HERE, move_to};
        let status = Arc::new(std::sync::atomic::AtomicU16::new(200));
        let (base, seen) = control_server(status.clone()).await;
        let state = AppState::new(None, None);
        assert!(state.session().unwrap().signed_in(identity()));
        let mut session = test_session(&sample(), Arc::new(AtomicBool::new(true)));
        session.http = Client::builder().no_proxy().build().unwrap();
        session.url = format!("{base}/connect-state/v1/devices/test");
        session.connection = "fake-connection".into();
        let directory = session.directory.clone();
        state.connect.inner.lock().await.session = Some(session);
        let last = || seen.lock().unwrap().last().cloned().unwrap();
        let count = || seen.lock().unwrap().len();
        // The public API can't be reached at this address, so a success never used it.
        let go = |id: &str, uris: &[&str]| {
            let uris = uris.iter().map(|uri| uri.to_string()).collect();
            move_to(&state, id.to_owned(), uris, 42_000, "invalid")
        };
        let (a, b) = ("spotify:track:a", "spotify:track:b");

        assert!(
            go("phone", &[a, "file:///x.mp3", b])
                .await
                .unwrap()
                .is_none()
        );
        let (path, body) = last();
        assert_eq!(path, "/connect-state/v1/player/command/from/test/to/phone");
        let command = &body["command"];
        assert_eq!(command["endpoint"], "play");
        assert_eq!(
            command["context"]["pages"],
            serde_json::json!([{"tracks":[{"uri":a},{"uri":b}]}])
        );
        assert_eq!(command["options"]["seek_to"], 42_000);
        assert!(command["logging_params"]["command_id"].is_string());

        // Music that's already on another device keeps its own queue.
        assert!(go("speaker", &[]).await.unwrap().is_none());
        let (path, body) = last();
        assert_eq!(
            path,
            "/connect-state/v1/connect/transfer/from/test/to/speaker"
        );
        assert_eq!(body["transfer_options"]["restore_paused"], "resume");

        // Nothing is playing elsewhere, so there's nothing to stop.
        directory.update(&cluster_with_phone("here", 1, true), "here");
        assert!(go(HERE, &[a, b]).await.unwrap().is_none());
        assert_eq!(count(), 2);

        // Reported 5 seconds ago, by Spotify's clock.
        let mut playing = cluster_with_phone("here", 2, false);
        let mut player = field(&playing, 3).unwrap().to_vec();
        let mut track = vec![];
        bytes(&mut track, 1, b.as_bytes());
        number(&mut player, 1, 10_000);
        bytes(&mut player, 7, &track);
        number(&mut player, 10, 30_000);
        number(&mut player, 11, 180_000);
        let mut cluster = vec![];
        number(&mut cluster, 1, 2);
        bytes(&mut cluster, 2, b"phone");
        bytes(&mut cluster, 3, &player);
        for entry in fields(&playing, 4) {
            bytes(&mut cluster, 4, entry);
        }
        number(&mut cluster, 9, 15_000);
        playing = cluster;
        directory.update(&playing, "here");
        assert!(go(HERE, &[a]).await.is_err()); // not in Marble's queue
        assert_eq!(count(), 2);
        let spot = go(HERE, &[a, b]).await.unwrap().unwrap();
        assert_eq!(spot.uri, b);
        assert!((35_000..37_000).contains(&spot.position_ms));
        let (path, body) = last();
        assert_eq!(path, "/connect-state/v1/player/command/from/test/to/phone");
        assert_eq!(body["command"]["endpoint"], "pause");

        // No clear answer may still have worked, so nothing else is tried.
        status.store(500, Ordering::SeqCst);
        let error = format!("{:?}", go("phone", &[a]).await.unwrap_err());
        assert!(error.contains("didn’t answer"), "{error}");
        // Refused: asked once, then the public API, which can't be reached here.
        status.store(404, Ordering::SeqCst);
        let error = format!("{:?}", go("phone", &[a]).await.unwrap_err());
        assert!(!error.contains("didn’t answer"), "{error}");
        assert_eq!(count(), 5);
        // Rate limited: one request, then none until the wait is over.
        status.store(429, Ordering::SeqCst);
        for _ in 0..3 {
            let error = format!("{:?}", go("phone", &[a]).await.unwrap_err());
            assert!(error.contains("(429)"), "{error}");
        }
        assert_eq!(count(), 6);
        // Reporting songs carries on.
        assert!(state.connect.inner.lock().await.allowed());
    }

    #[tokio::test]
    async fn stopping_says_paused_before_the_device_goes_inactive() {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/devices/test", socket.local_addr().unwrap());
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let records = seen.clone();
        let server = tokio::spawn(async move {
            loop {
                let (stream, _) = socket.accept().await.unwrap();
                let records = records.clone();
                tokio::spawn(async move {
                    let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                        let records = records.clone();
                        async move {
                            let path = req.uri().to_string();
                            let body = req.into_body().collect().await.unwrap().to_bytes();
                            records.lock().unwrap().push((path, body));
                            Ok::<_, std::convert::Infallible>(hyper::Response::new(Full::new(
                                Bytes::new(),
                            )))
                        }
                    });
                    let _ = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        let mut p = sample();
        p.timestamp_ms -= 5000;
        let mut session = Session {
            id: "test".into(),
            identity: identity(),
            http: Client::builder().no_proxy().build().unwrap(),
            url,
            connection: "fake-connection".into(),
            last: Some(p.clone()),
            started: p.timestamp_ms,
            active: Arc::new(AtomicBool::new(true)),
            claiming: Arc::new(AtomicBool::new(true)),
            alive: Arc::new(AtomicBool::new(true)),
            asked: LastCommand::default(),
            directory: Arc::default(),
            listener: tokio::spawn(std::future::pending()),
        };
        session.leave().await.unwrap();
        {
            let seen = seen.lock().unwrap();
            assert_eq!(seen.len(), 2);
            assert_eq!(seen[0].0, "/devices/test");
            assert_eq!(seen[1].0, "/devices/test/inactive?notify=false");
            let player = field(field(&seen[0].1, 2).unwrap(), 2).unwrap();
            assert_eq!(field(field(player, 7).unwrap(), 1), Some(p.uri.as_bytes()));
            // is_playing=12 stays set for a loaded song, and is_paused=13 says it stopped.
            assert!(player.windows(4).any(|w| w == [12 << 3, 1, 13 << 3, 1]));
        }
        assert!(session.last.is_none());

        // Another device took over, so a paused song here must not take the account back.
        session.last = Some(p);
        session.leave().await.unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[2].0, "/devices/test/inactive?notify=false");
        server.abort();
    }

    #[tokio::test]
    async fn fake_connect_server_observes_registration_update_and_rate_limit() {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://{}/connect-state/v1/devices/test-device",
            socket.local_addr().unwrap()
        );
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let records = seen.clone();
        let server = tokio::spawn(async move {
            loop {
                let (stream, _) = socket.accept().await.unwrap();
                let records = records.clone();
                tokio::spawn(async move {
                    let _ = http1::Builder::new()
                        .serve_connection(
                            TokioIo::new(stream),
                            service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                                let records = records.clone();
                                async move {
                                    assert_eq!(req.headers()["authorization"], "Bearer test-token");
                                    assert_eq!(req.headers()["client-token"], "test-client");
                                    assert_eq!(
                                        req.headers()["x-spotify-connection-id"],
                                        "fake-connection"
                                    );
                                    assert_eq!(
                                        req.headers()["content-type"],
                                        "application/x-protobuf"
                                    );
                                    assert_eq!(req.method(), hyper::Method::PUT);
                                    assert_eq!(
                                        req.uri().path(),
                                        "/connect-state/v1/devices/test-device"
                                    );
                                    let body = req.into_body().collect().await.unwrap().to_bytes();
                                    let n = {
                                        let mut records = records.lock().unwrap();
                                        records.push(body);
                                        records.len()
                                    };
                                    let mut cluster = vec![];
                                    bytes(&mut cluster, 2, b"test-device");
                                    let mut response = hyper::Response::builder();
                                    if n == 3 {
                                        response = response.status(429).header("Retry-After", "42");
                                    }
                                    Ok::<_, std::convert::Infallible>(
                                        response.body(Full::new(Bytes::from(cluster))).unwrap(),
                                    )
                                }
                            }),
                        )
                        .await;
                });
            }
        });
        let http = Client::builder().no_proxy().build().unwrap();
        let identity = identity();
        let reg = state_body("test-device", None, 0, true);
        let p = sample();
        let update = state_body("test-device", Some(&p), p.timestamp_ms, false);
        assert_eq!(
            cluster_device(
                &put(&http, &identity, &url, "fake-connection", reg.clone())
                    .await
                    .unwrap()
            ),
            Some("test-device")
        );
        put(&http, &identity, &url, "fake-connection", update.clone())
            .await
            .unwrap();
        let result = put(&http, &identity, &url, "fake-connection", update.clone()).await;
        assert!(
            matches!(result, Err(Failure::RateLimited(Some(until))) if until >= Instant::now() + Duration::from_secs(41))
        );
        let recorded = seen.lock().unwrap();
        assert_eq!(recorded.len(), 3); // No automatic retry.
        assert_eq!(recorded[0].as_ref(), reg);
        assert_eq!(recorded[1].as_ref(), update);
        server.abort();
    }
}
