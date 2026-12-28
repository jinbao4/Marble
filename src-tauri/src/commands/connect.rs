//! Opt-in Spotify Connect presence, completely separate from media acquisition.
//! Protocol sources and limits: docs/connect.md.
use std::{
    io::Read,
    sync::{
        Arc,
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

use crate::{
    auth::{Identity, now_ms},
    state::{AppState, catalog_uri},
};

const LIMIT: usize = 2 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);
const RESOLVER: &str = "https://apresolve.spotify.com/?type=dealer-g2&type=spclient";
type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Debug)]
enum Failure {
    Network,
    Refused,
    RateLimited(Option<Instant>),
}

fn retry_after(value: Option<&str>) -> Option<Instant> {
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
fn number(out: &mut Vec<u8>, field: u64, n: u64) {
    if n != 0 {
        varint(out, field << 3);
        varint(out, n);
    }
}
fn bytes(out: &mut Vec<u8>, field: u64, value: &[u8]) {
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
    number(&mut capabilities, 7, 1); // is_observable
    bytes(&mut capabilities, 9, b"audio/track");
    number(&mut capabilities, 13, 1); // disable_volume
    number(&mut capabilities, 23, 1); // supports_gzip_pushes
    // Do not claim remote control or transfer support.
    let mut info = vec![];
    number(&mut info, 1, 1); // can_play
    bytes(&mut info, 3, b"Marble");
    bytes(&mut info, 4, &capabilities);
    bytes(&mut info, 6, env!("CARGO_PKG_VERSION").as_bytes());
    number(&mut info, 7, 1); // COMPUTER
    bytes(&mut info, 10, id.as_bytes());
    let mut player = vec![];
    if let Some(p) = playback {
        number(&mut player, 1, p.timestamp_ms);
        let mut track = vec![];
        bytes(&mut track, 1, p.uri.as_bytes());
        bytes(&mut player, 7, &track);
        double(&mut player, 9, if p.playing { 1. } else { 0. });
        number(&mut player, 10, p.position_ms);
        number(&mut player, 11, p.duration_ms);
        // Connect's is_playing denotes a loaded track (also when paused).
        number(&mut player, 12, 1);
        number(&mut player, 13, (!p.playing) as u64);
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
fn field(mut input: &[u8], wanted: u64) -> Option<&[u8]> {
    while !input.is_empty() {
        let key = read_varint(&mut input)?;
        let length = match key & 7 {
            0 => {
                read_varint(&mut input)?;
                continue;
            }
            1 => 8,
            2 => usize::try_from(read_varint(&mut input)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (value, rest) = input.split_at_checked(length)?;
        if key >> 3 == wanted && key & 7 == 2 {
            return Some(value);
        }
        input = rest;
    }
    None
}
fn cluster_device(cluster: &[u8]) -> Option<&str> {
    std::str::from_utf8(field(cluster, 2)?).ok()
}

fn payload(message: &Value) -> Option<Vec<u8>> {
    let encoded = message["payloads"].as_array()?.first()?.as_str()?;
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
        if data.len() > 125 {
            return Err(Failure::Network);
        }
        let mut mask = [0u8; 4];
        SystemRandom::new()
            .fill(&mut mask)
            .map_err(|_| Failure::Network)?;
        let mut frame = vec![0x80 | opcode, 0x80 | data.len() as u8];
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
    listener: tokio::task::JoinHandle<()>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.listener.abort();
    }
}
impl Session {
    /// Spotify tells other apps when a song pauses, but not when a device goes away.
    /// Without this, Discord shows the song until it would have ended.
    async fn stop(&mut self) -> Result<()> {
        // After a takeover the account belongs to the other device, so say nothing.
        let ours = self.claiming.swap(false, Ordering::SeqCst);
        self.active.store(false, Ordering::SeqCst);
        let started = std::mem::take(&mut self.started);
        let Some(mut last) = self.last.take().filter(|last| ours && last.playing) else {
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
        let body = state_body(&self.id, Some(&last), started, false);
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
                if message["type"] == "message" && message["uri"].as_str().is_some_and(|uri| uri.starts_with("hm://connect-state/v1/cluster")) {
                    if let Some(raw) = payload(&message)
                        && let Some(cluster) = field(&raw, 1)
                        && let Some(new_id) = cluster_device(cluster)
                        && is_takeover(&active, &claiming, &id, new_id)
                    { let _ = app.emit_to("main", "spotify-connect-takeover", ()); }
                }
            }
        }
    }
    alive.store(false, Ordering::SeqCst);
}

#[derive(Default)]
struct RateLimit {
    cooldown: Option<Instant>,
    rate_without_deadline: bool,
}
impl RateLimit {
    fn can_send(&self) -> bool {
        !self.rate_without_deadline && self.cooldown.is_none_or(|t| Instant::now() >= t)
    }
    fn failed(&mut self, failure: Failure) {
        match failure {
            Failure::RateLimited(Some(until)) => self.cooldown = Some(until),
            Failure::RateLimited(None) => self.rate_without_deadline = true,
            _ => {}
        }
    }
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    // Last real audio snapshot, even if a request was skipped or failed.
    observed: Option<Playback>,
    rate: RateLimit,
    blocked: bool,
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
    fn allowed(&self) -> bool {
        !self.blocked && self.rate.can_send()
    }
    fn failed(&mut self, failure: Failure) {
        if matches!(failure, Failure::Refused) {
            self.blocked = true;
        }
        self.rate.failed(failure);
    }
    fn action(&mut self, playback: Option<&Playback>) -> UpdateAction {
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
        } else if self
            .session
            .as_ref()
            .is_some_and(|s| s.alive.load(Ordering::SeqCst))
        {
            UpdateAction::Report
        } else if real_play {
            // Reuse the same device ID. Keep any dead session for quit/sign-out
            // cleanup until a new registration succeeds; never reconnect in a loop.
            UpdateAction::Register
        } else {
            UpdateAction::Ignore
        }
    }
    async fn remove(&mut self) {
        self.observed = None;
        if let Some(mut session) = self.session.take() {
            session.listener.abort();
            if self.rate.can_send()
                && let Err(e) = session.stop().await
            {
                self.failed(e);
            }
            if self.rate.can_send() {
                if let Err(e) = request(authenticated(
                    session.http.delete(&session.url),
                    &session.identity,
                ))
                .await
                {
                    self.failed(e);
                }
            }
        }
    }
}
impl Reporter {
    pub fn device_id(&self) -> &str {
        &self.id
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
        playback: Option<Playback>,
    ) {
        if sequence == 0
            || self.latest.fetch_max(sequence, Ordering::SeqCst) >= sequence
            || self.is_quitting()
        {
            return;
        }
        let epoch = self.epoch.load(Ordering::SeqCst);
        let current = || {
            self.latest.load(Ordering::SeqCst) == sequence
                && self.epoch.load(Ordering::SeqCst) == epoch
                && !self.is_quitting()
        };
        let mut inner = self.inner.lock().await;
        if !current() {
            return;
        }
        let Ok(identity) = state.identity() else {
            inner.remove().await;
            return;
        };
        if !enabled {
            inner.remove().await;
            return;
        }
        if inner
            .session
            .as_ref()
            .is_some_and(|s| s.identity != identity)
        {
            inner.remove().await;
        }
        if !current() {
            return;
        }
        let playback = playback.filter(Playback::valid);
        let action = inner.action(playback.as_ref());
        if action == UpdateAction::Ignore {
            return;
        }
        if action == UpdateAction::Register {
            let Ok(http) = state.http() else {
                return;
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
                put(
                    &http,
                    &identity,
                    &url,
                    &connection,
                    state_body(&self.id, None, 0, true),
                )
                .await?;
                let active = Arc::new(AtomicBool::new(false));
                let claiming = Arc::new(AtomicBool::new(false));
                let alive = Arc::new(AtomicBool::new(true));
                let listener = tokio::spawn(listen(
                    dealer,
                    app.clone(),
                    self.id.clone(),
                    active.clone(),
                    claiming.clone(),
                    alive.clone(),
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
                    listener,
                })
            }
            .await;
            match setup {
                Ok(session) => inner.session = Some(session),
                Err(e) => {
                    inner.failed(e);
                    return;
                }
            }
        }
        if !current() {
            return;
        }
        let session = inner.session.as_mut().unwrap();
        if playback
            .as_ref()
            .zip(session.last.as_ref())
            .is_some_and(|(a, b)| a.same_change(b))
        {
            return;
        }
        let result = if let Some(p) = playback {
            // A paused selection is never a new play. After a takeover, ignore
            // the resulting pause instead of claiming the account back.
            if !p.playing
                && (!session.claiming.load(Ordering::SeqCst)
                    || session
                        .last
                        .as_ref()
                        .is_none_or(|last| last.source != p.source || last.uri != p.uri))
            {
                session.last = Some(p);
                return;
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
                    return;
                }
                session.claiming.store(true, Ordering::SeqCst);
            }
            if session.started == 0 || (p.playing && !session.active.load(Ordering::SeqCst)) {
                session.started = p.timestamp_ms;
            }
            let body = state_body(&self.id, Some(&p), session.started, false);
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
        if let Err(e) = result {
            inner.failed(e);
        }
    }
}

#[tauri::command]
pub async fn connect_update(
    app: AppHandle,
    state: State<'_, AppState>,
    sequence: u64,
    enabled: bool,
    playback: Option<Playback>,
) -> crate::error::Result<()> {
    state
        .connect
        .update(&app, &state, sequence, enabled, playback)
        .await;
    Ok(())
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
    use std::sync::Mutex as StdMutex;

    fn sample() -> Playback {
        Playback {
            uri: "spotify:track:1234567890123456789012".into(),
            position_ms: 12345,
            duration_ms: 180000,
            playing: true,
            timestamp_ms: now_ms(),
            source: 1,
            seek: 0,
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

    #[tokio::test]
    async fn dead_dealer_registers_once_on_next_real_play_not_seek_or_tick() {
        let mut inner = Inner::default();
        let p = sample();
        assert_eq!(inner.action(Some(&p)), UpdateAction::Register);
        let alive = Arc::new(AtomicBool::new(true));
        inner.session = Some(Session {
            id: "test".into(),
            identity: identity(),
            http: Client::new(),
            url: "https://example.invalid/connect-state/v1/devices/test".into(),
            connection: "fake-connection".into(),
            last: Some(p.clone()),
            started: p.timestamp_ms,
            active: Arc::new(AtomicBool::new(true)),
            claiming: Arc::new(AtomicBool::new(true)),
            alive: alive.clone(),
            listener: tokio::spawn(std::future::pending()),
        });
        assert_eq!(inner.action(Some(&p)), UpdateAction::Report);
        alive.store(false, Ordering::SeqCst);
        let mut seek = p.clone();
        seek.seek += 1;
        seek.position_ms += 1000;
        assert_eq!(inner.action(Some(&seek)), UpdateAction::Ignore);
        assert_eq!(inner.action(Some(&seek)), UpdateAction::Ignore);
        let mut pause = seek.clone();
        pause.playing = false;
        assert_eq!(inner.action(Some(&pause)), UpdateAction::Ignore);
        assert_eq!(inner.action(Some(&seek)), UpdateAction::Register);
        // Even if that attempted registration failed, don't retry the same play.
        inner.failed(Failure::Network);
        assert_eq!(inner.action(Some(&seek)), UpdateAction::Ignore);
        assert!(inner.session.is_some()); // Still available for cleanup.
        assert!(!inner.blocked);
        let mut next = seek;
        next.source += 1;
        assert_eq!(inner.action(Some(&next)), UpdateAction::Register);
    }

    #[test]
    fn reconnect_waits_for_retry_after_and_a_new_play() {
        let mut inner = Inner::default();
        let p = sample();
        assert_eq!(inner.action(Some(&p)), UpdateAction::Register);
        inner.failed(Failure::RateLimited(Some(
            Instant::now() + Duration::from_secs(30),
        )));
        let mut next = p;
        next.source += 1;
        assert_eq!(inner.action(Some(&next)), UpdateAction::Ignore);
        inner.rate.cooldown = Some(Instant::now()); // Cooldown expired; no timer retry.
        next.seek += 1;
        assert_eq!(inner.action(Some(&next)), UpdateAction::Ignore);
        assert_eq!(inner.action(None), UpdateAction::Ignore);
        assert_eq!(inner.action(Some(&next)), UpdateAction::Register);
        inner.failed(Failure::Refused);
        next.source += 1;
        assert_eq!(inner.action(Some(&next)), UpdateAction::Ignore);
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
        assert_eq!(inner.action(Some(&sample())), UpdateAction::Register);
        verify.cooldown = Some(Instant::now());
        inner.failed(Failure::RateLimited(None));
        assert!(!inner.allowed());
        assert!(verify.can_send());
        // Missing Retry-After also affects only the service that returned it.
        let mut fresh = Inner::default();
        verify.failed(Failure::RateLimited(None));
        assert!(!verify.can_send());
        assert_eq!(fresh.action(Some(&sample())), UpdateAction::Register);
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
