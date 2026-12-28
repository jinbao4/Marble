//! Metadata for the existing discovery screens. No playback license calls.
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use reqwest::StatusCode;
use serde_json::{Value, json};
use tauri::State;

use super::{
    connect::{Order, Sent, retry_after},
    library, liked,
};
use crate::{
    auth::Identity,
    error::{Error, Result},
    models::{
        CreditGroup, Credits, Device, DeviceKind, Genre, GenrePage, GenreSection, Person, Preview,
        Spot,
    },
    state::{AppState, artwork, catalog_uri},
};

fn text(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn missing(what: &str) -> Error {
    Error::Other(format!("Spotify didn’t return {what}."))
}

fn require(uri: &str, prefix: &str) -> Result<()> {
    if catalog_uri(uri, prefix) {
        Ok(())
    } else {
        Err(Error::InvalidInput("Invalid Spotify URI."))
    }
}

fn add_credits(credits: &mut Credits, data: &Value) -> Result<usize> {
    let rows = data["contributors"]["items"]
        .as_array()
        .ok_or_else(|| missing("song credits"))?;
    for row in rows {
        let Some(name) = text(&row["name"]) else {
            continue;
        };
        let role = text(&row["roleGroup"]["name"])
            .or_else(|| text(&row["role"]))
            .unwrap_or("Contributors");
        let uri = text(&row["uri"])
            .filter(|id| catalog_uri(id, "spotify:artist:"))
            .map(str::to_owned);
        let index = credits
            .groups
            .iter()
            .position(|g| g.role == role)
            .unwrap_or_else(|| {
                credits.groups.push(CreditGroup {
                    role: role.into(),
                    people: vec![],
                });
                credits.groups.len() - 1
            });
        let people = &mut credits.groups[index].people;
        if !people.iter().any(|p| p.name == name && p.uri == uri) {
            people.push(Person {
                name: name.into(),
                uri,
            });
        }
    }
    for source in data["sources"]["items"].as_array().into_iter().flatten() {
        if let Some(label) = text(&source["name"]).or_else(|| text(source))
            && !credits.sources.iter().any(|s| s == label)
        {
            credits.sources.push(label.into());
        }
    }
    Ok(rows.len())
}

#[tauri::command]
pub async fn credits(state: State<'_, AppState>, uri: String) -> Result<Credits> {
    require(&uri, "spotify:track:")?;
    let mut result = Credits {
        groups: vec![],
        sources: vec![],
    };
    let mut offset = 0;
    let identity = state.identity()?;
    loop {
        let doc = state
            .pathfinder_as(
                &identity,
                "queryTrackCreditsGroupedModal",
                "c5ac6204bd7548b8c191923166af82bd119ae3ac6d775354d56ed0dbe54bba3d",
                json!({"trackUri":uri,"contributorsLimit":100,"contributorsOffset":offset,
                    "enableAiDisclosure":false}),
            )
            .await?;
        let song = &doc["data"]["trackUnion"];
        if text(&song["uri"]).is_some_and(|id| id != uri) {
            return Err(missing("the requested track"));
        }
        let data = &song["creditsTrait"];
        let count = add_credits(&mut result, data)?;
        offset += count;
        if data["contributors"]["totalCount"]
            .as_u64()
            .map_or(count < 100, |n| offset as u64 >= n)
        {
            return Ok(result);
        }
        if count == 0 || offset >= 10000 {
            return Err(missing("complete song credits"));
        }
    }
}

fn is_following(data: &Value, uri: &str) -> Result<bool> {
    let artist = &data["data"]["artistUnion"];
    if artist["uri"] != uri {
        return Err(missing("the requested artist"));
    }
    artist["saved"]
        .as_bool()
        .ok_or_else(|| missing("follow status"))
}

#[tauri::command]
pub async fn following(state: State<'_, AppState>, uri: String) -> Result<bool> {
    require(&uri, "spotify:artist:")?;
    let doc = state
        .pathfinder(
            "queryArtistOverview",
            super::artists::OVERVIEW,
            json!({"uri":uri,"locale":""}),
        )
        .await?;
    is_following(&doc, &uri)
}

#[tauri::command]
pub async fn set_following(state: State<'_, AppState>, uri: String, following: bool) -> Result<()> {
    require(&uri, "spotify:artist:")?;
    liked::set_saved(&state, &uri, following).await
}

/// Authenticated JSON calls outside Pathfinder. Never retry refusals, including writes.
async fn spotify(state: &AppState, request: reqwest::RequestBuilder) -> Result<Value> {
    spotify_as(state, &state.identity()?, request, None).await
}

async fn spotify_as(
    state: &AppState,
    identity: &Identity,
    request: reqwest::RequestBuilder,
    picker: Option<&mut DevicePicker>,
) -> Result<Value> {
    if let Some(seconds) = picker.as_ref().and_then(|p| p.remaining()) {
        return Err(wait_for_devices(seconds));
    }
    // A sign-out can race the second step of a lookup or transfer.
    if state.session()?.current.as_ref() != Some(identity) {
        return Err(missing("the current session"));
    }
    let response = request
        .bearer_auth(&identity.access_token)
        .header("Accept", "application/json")
        .send()
        .await?;
    spotify_response(state, identity, response, picker).await
}

async fn spotify_response(
    state: &AppState,
    identity: &Identity,
    response: reqwest::Response,
    picker: Option<&mut DevicePicker>,
) -> Result<Value> {
    match response.status() {
        StatusCode::UNAUTHORIZED => Err(state.unauthorized(identity)),
        StatusCode::FORBIDDEN => {
            let doc: Value = response.json().await.unwrap_or_default();
            Err(Error::Other(
                if doc["error"]["reason"] == "PREMIUM_REQUIRED" {
                    "Spotify only lets Premium accounts do this."
                } else {
                    "Spotify hasn’t granted this account permission for this action."
                }
                .into(),
            ))
        }
        StatusCode::TOO_MANY_REQUESTS => {
            let until = retry_after(
                response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|h| h.to_str().ok()),
            );
            if let Some(picker) = picker {
                picker.wait(until);
            }
            let wait = until.map(remaining_seconds);
            Err(Error::Network(wait.map_or_else(
                || "Spotify is rate limiting this action (429). Try again later.".into(),
                |s| format!("Spotify asked Marble to wait {s} seconds (429)."),
            )))
        }
        // Player actions can succeed with an empty body, or one that isn't JSON.
        status if status.is_success() => {
            Ok(serde_json::from_slice(&response.bytes().await?).unwrap_or(Value::Null))
        }
        status => Err(Error::Network(format!("Spotify returned {status}."))),
    }
}

fn station_uri(data: &Value) -> Result<&str> {
    data["mediaItems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| text(&entry["uri"]))
        .find(|uri| catalog_uri(uri, "spotify:playlist:"))
        .ok_or_else(|| missing("a radio playlist for this selection"))
}

#[tauri::command]
pub async fn radio(state: State<'_, AppState>, uri: String) -> Result<library::PlaylistDetail> {
    if !catalog_uri(&uri, "spotify:track:") && !catalog_uri(&uri, "spotify:artist:") {
        return Err(Error::InvalidInput("Radio needs a track or artist."));
    }
    let request = state
        .http()?
        .get(format!(
            "https://spclient.wg.spotify.com/inspiredby-mix/v2/seed_to_playlist/{uri}"
        ))
        .query(&[("response-format", "json")]);
    let station = spotify(&state, request).await?;
    library::playlist_tracks(state, station_uri(&station)?.into()).await
}

const BROWSE_ALL: &str = "dbd8b55e09a58afc52eab438bc228ba28fd72ac2f2148c6c26354980e4579001";
const BROWSE_PAGE: &str = "b59fec47e2f28e739e0932e3213132c4feea2d7b0c931872d7d636e83f9d4796";

fn colour(v: &Value) -> String {
    let hex = text(v).unwrap_or("").trim_start_matches('#');
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("#{}", hex.to_ascii_lowercase())
    } else {
        "#42465a".into()
    }
}

fn title(v: &Value) -> Option<&str> {
    text(&v["title"]["transformedLabel"])
        .or_else(|| text(&v["title"]))
        .or_else(|| text(&v["name"]))
}

fn tile(item: &Value) -> Option<Genre> {
    let data = &item["content"]["data"];
    let card = &data["data"]["cardRepresentation"];
    let uri = text(&item["uri"]).filter(|id| catalog_uri(id, "spotify:page:"))?;
    Some(Genre {
        uri: uri.into(),
        name: title(card)?.into(),
        colour: colour(&card["backgroundColor"]["hex"]),
        image: artwork(&card["artwork"], 300),
    })
}

fn shelf(row: &Value) -> Option<GenreSection> {
    let mut seen = HashSet::new();
    let playlists: Vec<_> = row["sectionItems"]["items"]
        .as_array()?
        .iter()
        .filter_map(|item| library::playlist(&item["content"]["data"]))
        .filter(|pl| seen.insert(pl.uri.clone()))
        .collect();
    if playlists.is_empty() {
        return None;
    }
    Some(GenreSection {
        title: title(&row["data"]).unwrap_or("Playlists").into(),
        playlists,
    })
}

async fn browse(state: &AppState, uri: Option<&str>) -> Result<(Value, Vec<Value>)> {
    let (op, hash, key) = if uri.is_some() {
        ("browsePage", BROWSE_PAGE, "browse")
    } else {
        ("browseAll", BROWSE_ALL, "browseStart")
    };
    let identity = state.identity()?;
    let mut offset = 0;
    let mut rows = Vec::new();
    let mut header = Value::Null;
    loop {
        let mut vars = json!({"pagePagination":{"offset":offset,"limit":10},
            "sectionPagination":{"offset":0,"limit":if uri.is_some(){20}else{99}},
            "browseEndUserIntegration":"INTEGRATION_WEB_PLAYER"});
        if let Some(id) = uri {
            vars["uri"] = id.into();
            vars["includeEpisodeContentRatingsV2"] = false.into();
        }
        let doc = state.pathfinder_as(&identity, op, hash, vars).await?;
        let page = &doc["data"][key];
        if offset == 0 {
            header = page["header"].clone();
        }
        let page = &page["sections"];
        let items = page["items"]
            .as_array()
            .ok_or_else(|| missing("browse sections"))?;
        let empty = items.is_empty();
        rows.extend_from_slice(items);
        let Some(next) = page["pagingInfo"]["nextOffset"].as_u64() else {
            break;
        };
        if empty || next <= offset || next > 1000 {
            return Err(missing("consistent browse pages"));
        }
        offset = next;
    }
    Ok((header, rows))
}

#[tauri::command]
pub async fn genres(state: State<'_, AppState>) -> Result<Vec<Genre>> {
    let (_, rows) = browse(&state, None).await?;
    let mut seen = HashSet::new();
    Ok(rows
        .iter()
        .flat_map(|row| {
            row["sectionItems"]["items"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .filter_map(tile)
        .filter(|g| seen.insert(g.uri.clone()))
        .collect())
}

#[tauri::command]
pub async fn genre(state: State<'_, AppState>, uri: String) -> Result<GenrePage> {
    require(&uri, "spotify:page:")?;
    let (header, rows) = browse(&state, Some(&uri)).await?;
    Ok(GenrePage {
        genre: Genre {
            uri,
            name: title(&header)
                .ok_or_else(|| missing("a genre name"))?
                .into(),
            colour: colour(&header["color"]["hex"]),
            image: artwork(&header["artwork"], 400),
        },
        sections: rows.iter().filter_map(shelf).collect(),
    })
}

fn cdn_url(raw: &str, domains: &[&str]) -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(raw).ok()?;
    let host = url.domain()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || !domains
            .iter()
            .any(|&d| host == d || host.strip_suffix(d).is_some_and(|s| s.ends_with('.')))
    {
        return None;
    }
    Some(url)
}

fn canvas(doc: &Value, uri: &str) -> Result<Option<String>> {
    let track = &doc["data"]["trackUnion"];
    if !track.is_object()
        || text(&track["uri"]).is_some_and(|id| id != uri)
        || doc["errors"].as_array().is_some_and(|e| !e.is_empty())
    {
        return Err(missing("cover video information"));
    }
    Ok(text(&track["canvas"]["url"])
        .and_then(|s| cdn_url(s, &["scdn.co"]))
        .filter(|url| url.path().to_ascii_lowercase().ends_with(".mp4"))
        .map(String::from))
}

#[tauri::command]
pub async fn cover_video(state: State<'_, AppState>, uri: String) -> Result<Option<String>> {
    require(&uri, "spotify:track:")?;
    let doc = state
        .pathfinder(
            "canvas",
            "575138ab27cd5c1b3e54da54d0a7cc8d85485402de26340c2145f0f6bb5e7a9f",
            json!({"trackUri":uri}),
        )
        .await?;
    canvas(&doc, &uri)
}

// The public playlist embed supplies only preview metadata. Join by URI so
// unavailable tracks never shift the artwork or credits onto a different song.
const DISCOVER_PLAYLIST: &str = "37i9dQZF1DXcBWIGoYBM5M";
fn clip(v: &Value) -> Option<String> {
    let url = cdn_url(text(&v["url"])?, &["scdn.co", "spotifycdn.com"])?;
    let path = url.path().to_ascii_lowercase();
    let format = text(&v["format"]).unwrap_or("").to_ascii_uppercase();
    let recognised = path.ends_with(".mp3")
        || path.ends_with(".m4a")
        || (path.starts_with("/mp3-preview/") && format.starts_with("MP3"))
        || (path.starts_with("/m4a-preview/")
            && (format.starts_with("M4A") || format.starts_with("AAC")));
    if !recognised
        || v["durationMs"]
            .as_u64()
            .is_some_and(|n| !(20000..=40000).contains(&n))
    {
        return None;
    }
    Some(url.into())
}

fn preview_list(page: &str, tracks: Vec<crate::models::Track>) -> Result<Vec<Preview>> {
    let json = page
        .split_once("id=\"__NEXT_DATA__\"")
        .and_then(|(_, s)| s.split_once('>'))
        .and_then(|(_, s)| s.split_once("</script>"))
        .map(|(s, _)| s)
        .ok_or_else(|| missing("preview metadata"))?;
    let doc: Value = serde_json::from_str(json).map_err(|_| missing("preview metadata"))?;
    let rows = doc
        .pointer("/props/pageProps/state/data/entity/trackList")
        .and_then(Value::as_array)
        .ok_or_else(|| missing("preview tracks"))?;
    let mut clips: std::collections::HashMap<_, _> = rows
        .iter()
        .filter_map(|row| Some((text(&row["uri"])?, clip(&row["audioPreview"])?)))
        .collect();
    Ok(tracks
        .into_iter()
        .filter_map(|track| {
            Some(Preview {
                clip: clips.remove(track.uri.as_str())?,
                track,
            })
        })
        .collect())
}

#[tauri::command]
pub async fn previews(state: State<'_, AppState>) -> Result<Vec<Preview>> {
    let client = state.http()?;
    let playlist =
        library::playlist_tracks(state, format!("spotify:playlist:{DISCOVER_PLAYLIST}")).await?;
    if playlist.tracks.is_empty() {
        return Ok(vec![]);
    }
    let mut response = client
        .get(format!(
            "https://open.spotify.com/embed/playlist/{DISCOVER_PLAYLIST}"
        ))
        .header("Accept", "text/html")
        .send()
        .await?
        .error_for_status()?;
    if !response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|s| s.to_str().ok())
        .is_some_and(|s| s.starts_with("text/html"))
    {
        return Err(missing("preview metadata"));
    }
    let mut page = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if page.len() + chunk.len() > 2 * 1024 * 1024 {
            return Err(missing("a valid preview page"));
        }
        page.extend_from_slice(&chunk);
    }
    preview_list(
        std::str::from_utf8(&page).map_err(|_| missing("a valid preview page"))?,
        playlist.tracks,
    )
}

pub(super) const HERE: &str = "marble:here";
const PLAYER: &str = "https://api.spotify.com/v1/me/player";
/// How much of the queue goes along to another device.
const UPCOMING: usize = 50;
pub(super) fn valid_device(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}

fn device_list(doc: &Value, here: bool, active: Option<&str>) -> Result<Vec<Device>> {
    let items = doc["devices"]
        .as_array()
        .ok_or_else(|| missing("the list of devices"))?;
    let mut seen = HashSet::from([HERE]);
    let mut devices = vec![];
    for item in items {
        let Some(id) = text(&item["id"]).filter(|id| valid_device(id)) else {
            continue;
        };
        if item["is_restricted"] == true || !seen.insert(id) {
            continue;
        }
        let kind = match text(&item["type"])
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "computer" => DeviceKind::Computer,
            "smartphone" | "tablet" | "phone" => DeviceKind::Phone,
            "tv" | "avr" | "stb" | "gameconsole" => DeviceKind::Tv,
            _ => DeviceKind::Speaker,
        };
        devices.push(Device {
            id: id.into(),
            name: text(&item["name"]).unwrap_or("Spotify device").into(),
            kind,
            active: !here && active == Some(id),
            here: false,
        });
    }
    Ok(with_here(devices, here))
}

fn with_here(mut rows: Vec<Device>, playing: bool) -> Vec<Device> {
    if playing {
        for row in &mut rows {
            row.active = false;
        }
    }
    rows.insert(
        0,
        Device {
            id: HERE.into(),
            name: "Marble".into(),
            kind: DeviceKind::Computer,
            active: playing,
            here: true,
        },
    );
    rows
}

fn playing_on(doc: &Value) -> Option<&str> {
    if doc["is_playing"] != true {
        return None;
    }
    text(&doc["device"]["id"])
}

#[derive(Default)]
pub struct DevicePicker {
    until: Option<Instant>,
    cached: Option<CachedDevices>,
}

struct CachedDevices {
    generation: u64,
    at: Instant,
    rows: Vec<Device>,
}

fn remaining_seconds(until: Instant) -> u64 {
    until
        .saturating_duration_since(Instant::now())
        .as_millis()
        .div_ceil(1000) as u64
}

fn wait_for_devices(seconds: u64) -> Error {
    Error::Network(format!(
        "Try switching devices again in {seconds} seconds (429)."
    ))
}

impl DevicePicker {
    /// No retry timer. If Spotify gave no deadline, avoid repeated lookups for
    /// 30 seconds before another user-initiated attempt.
    fn wait(&mut self, until: Option<Instant>) {
        self.until = Some(until.unwrap_or_else(|| Instant::now() + Duration::from_secs(30)));
    }

    fn remaining(&self) -> Option<u64> {
        self.until.map(remaining_seconds).filter(|&n| n > 0)
    }

    fn cached(&self, generation: u64, playing: bool) -> Option<Vec<Device>> {
        let cached = self.cached.as_ref()?;
        // The REST result isn't a subscription. Keep it briefly across menu opens,
        // and only show older results as disabled rows during a server wait.
        let waiting = self.remaining().is_some();
        let ttl = if waiting { 120 } else { 10 };
        if cached.generation != generation || cached.at.elapsed() >= Duration::from_secs(ttl) {
            return None;
        }
        let mut rows = cached.rows.clone();
        if !waiting && rows.first()?.active != playing {
            return None;
        }
        if waiting {
            for row in &mut rows {
                row.active = row.here && playing;
            }
        }
        Some(rows)
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceMenu {
    devices: Vec<Device>,
    retry_seconds: Option<u64>,
}

/// Opening the picker never registers a device. Read the current Connect
/// session first. Dealer notifications must never trigger an HTTP fallback.
#[tauri::command]
pub async fn devices(
    state: State<'_, AppState>,
    playing: bool,
    local_only: Option<bool>,
) -> Result<Option<DeviceMenu>> {
    device_menu(&state, playing, local_only.unwrap_or(true), PLAYER).await
}

pub(super) async fn device_menu(
    state: &AppState,
    playing: bool,
    local_only: bool,
    player_url: &str,
) -> Result<Option<DeviceMenu>> {
    let identity = state.identity()?;
    let live = state.connect.live_devices(&identity).await;
    // Serialize fallback reads so rapid reopens share a result or a cooldown.
    let mut picker = state.device_picker.lock().await;
    let generation = state.session()?.generation;
    let result = |rows, wait| {
        let session = state.session()?;
        if session.generation != generation || session.current.as_ref() != Some(&identity) {
            return Err(missing("the current session"));
        }
        Ok(Some(DeviceMenu {
            devices: rows,
            retry_seconds: wait,
        }))
    };
    if let Some(rows) = live {
        return result(with_here(rows, playing), picker.remaining());
    }
    if let Some(rows) = picker.cached(generation, playing) {
        return result(rows, picker.remaining());
    }
    if let Some(wait) = picker.remaining() {
        return result(with_here(vec![], playing), Some(wait));
    }
    // Opening the menu or receiving a dealer event is a local read. Only
    // the explicit Find devices action can start a Web API lookup.
    if local_only {
        return Ok(None);
    }
    let http = state.http()?;
    let request = http.get(format!("{player_url}/devices"));
    let mut list = match spotify_as(state, &identity, request, Some(&mut picker)).await {
        Ok(list) => list,
        Err(_) if picker.remaining().is_some() => {
            let rows = picker
                .cached(generation, playing)
                .unwrap_or_else(|| with_here(vec![], playing));
            return result(rows, picker.remaining());
        }
        Err(e) => return Err(e),
    };
    if let Some(rows) = list["devices"].as_array_mut() {
        rows.retain(|row| row["id"].as_str() != Some(state.connect.device_id()));
    }
    let current = if !playing
        && list["devices"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|r| r["is_active"] == true && r["is_restricted"] != true)
        }) {
        // is_active alone can mean a paused player. Preserve the list if the
        // optional playback lookup is throttled.
        match spotify_as(state, &identity, http.get(player_url), Some(&mut picker)).await {
            Ok(doc) => doc,
            Err(_) if picker.remaining().is_some() => Value::Null,
            Err(e) => return Err(e),
        }
    } else {
        Value::Null
    };
    let rows = device_list(&list, playing, playing_on(&current))?;
    let menu = result(rows.clone(), picker.remaining())?;
    picker.cached = Some(CachedDevices {
        generation,
        at: Instant::now(),
        rows,
    });
    Ok(menu)
}

/// The song to start with and what follows it. Files on this computer can't play elsewhere.
fn playable(uris: Vec<String>) -> Result<Vec<String>> {
    let spotify =
        |uri: &String| catalog_uri(uri, "spotify:track:") || catalog_uri(uri, "spotify:episode:");
    if uris.first().is_some_and(|uri| !spotify(uri)) {
        return Err(Error::InvalidInput(
            "Files on this computer only play here.",
        ));
    }
    Ok(uris.into_iter().filter(spotify).take(UPCOMING).collect())
}

/// The song another device is on, if Marble's queue has it too.
fn queued(uri: Option<&str>, uris: &[String]) -> Result<String> {
    uri.filter(|uri| uris.iter().any(|u| u == uri))
        .map(str::to_owned)
        .ok_or_else(|| {
            Error::Other("That song isn’t in Marble’s queue. Search for it to play it here.".into())
        })
}

fn take_over(current: &Value, uris: &[String]) -> Result<Option<(String, Spot)>> {
    if current["is_playing"] != true {
        return Ok(None);
    }
    let device = playing_on(current)
        .filter(|id| valid_device(id))
        .ok_or_else(|| missing("the active device"))?;
    Ok(Some((
        device.into(),
        Spot {
            uri: queued(text(&current["item"]["uri"]), uris)?,
            position_ms: current["progress_ms"].as_u64().unwrap_or(0),
        },
    )))
}

/// Sends it over the live connection, as the web player does. False when there isn't one or
/// Spotify said no, so the public API can be asked instead.
async fn sent(
    state: &AppState,
    identity: &Identity,
    picker: &mut DevicePicker,
    order: &Order,
    device: &str,
) -> Result<bool> {
    match state.connect.send(identity, order, device).await {
        Some(Sent::Done) => {
            picker.cached = None;
            Ok(true)
        }
        None | Some(Sent::Refused) => Ok(false),
        Some(Sent::RateLimited(until)) => {
            picker.wait(until);
            Err(wait_for_devices(picker.remaining().unwrap_or(1)))
        }
        Some(Sent::Unknown) => Err(Error::Network(
            "Spotify didn’t answer. Check the other device before trying again.".into(),
        )),
    }
}

/// Moves the music. `uris` is Marble's queue from the current song on. When it's empty, the new
/// device carries on with what the account was playing. Moving here returns where to pick up.
#[tauri::command]
pub async fn play_on(
    state: State<'_, AppState>,
    id: String,
    uris: Vec<String>,
    position_ms: u64,
) -> Result<Option<Spot>> {
    move_to(&state, id, uris, position_ms, PLAYER).await
}

pub(super) async fn move_to(
    state: &AppState,
    id: String,
    uris: Vec<String>,
    position_ms: u64,
    player_url: &str,
) -> Result<Option<Spot>> {
    if !valid_device(&id) {
        return Err(Error::InvalidInput("Invalid Spotify device."));
    }
    let mut picker = state.device_picker.lock().await;
    if let Some(seconds) = picker.remaining() {
        return Err(wait_for_devices(seconds));
    }
    let identity = state.identity()?;
    let client = state.http()?;
    if id == HERE || id == state.connect.device_id() {
        match state.connect.elsewhere(&identity).await {
            Some(None) => return Ok(None),
            Some(Some(playing)) => {
                let uri = queued(Some(&playing.uri), &uris)?;
                let position_ms = playing.position_ms();
                if sent(
                    state,
                    &identity,
                    &mut picker,
                    &Order::Pause,
                    &playing.device,
                )
                .await?
                {
                    return Ok(Some(Spot { uri, position_ms }));
                }
            }
            None => {}
        }
        let current =
            spotify_as(state, &identity, client.get(player_url), Some(&mut picker)).await?;
        if playing_on(&current) == Some(state.connect.device_id()) {
            return Ok(None);
        }
        let Some((device, spot)) = take_over(&current, &uris)? else {
            return Ok(None);
        };
        let pause = client
            .put(format!("{player_url}/pause"))
            .query(&[("device_id", device)])
            .header("Content-Length", "0");
        spotify_as(state, &identity, pause, Some(&mut picker)).await?;
        picker.cached = None;
        return Ok(Some(spot));
    }
    let uris = playable(uris)?;
    let order = if uris.is_empty() {
        Order::Transfer
    } else {
        Order::Play {
            uris: uris.clone(),
            position_ms,
        }
    };
    if sent(state, &identity, &mut picker, &order, &id).await? {
        return Ok(None);
    }
    let request = if uris.is_empty() {
        client
            .put(player_url)
            .json(&json!({"device_ids":[id],"play":true}))
    } else {
        client
            .put(format!("{player_url}/play"))
            .query(&[("device_id", &id)])
            .json(&json!({"uris":uris,"position_ms":position_ms}))
    };
    spotify_as(state, &identity, request, Some(&mut picker)).await?;
    picker.cached = None;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_keep_group_order_and_deduplicate_across_pages() {
        let mut result = Credits {
            groups: vec![],
            sources: vec![],
        };
        let person =
            json!({"uri":"spotify:artist:p","roleGroup":{"name":"Written by"},"name":"Alex"});
        let data = json!({"contributors":{"items":[person,person,null,{"role":"Producer","name":"Alex","uri":"spotify:track:x"}]},
            "sources":{"items":[{"name":" A "},{"name":"A"},{"name":"B"}]}});
        assert_eq!(add_credits(&mut result, &data).unwrap(), 4);
        add_credits(&mut result, &data).unwrap();
        assert_eq!(result.sources, ["A", "B"]);
        assert_eq!(result.groups.len(), 2);
        assert_eq!(result.groups[0].role, "Written by");
        assert_eq!(result.groups[0].people.len(), 1);
        assert_eq!(
            result.groups[0].people[0].uri.as_deref(),
            Some("spotify:artist:p")
        );
        assert_eq!(result.groups[1].role, "Producer");
        assert!(result.groups[1].people[0].uri.is_none());
        assert!(add_credits(&mut result, &Value::Null).is_err());
    }

    #[test]
    fn unknown_follow_status_is_not_a_negative_answer() {
        let uri = "spotify:artist:a";
        for expected in [true, false] {
            let doc = json!({"data":{"artistUnion":{"uri":uri,"saved":expected}}});
            assert_eq!(is_following(&doc, uri).unwrap(), expected);
            assert!(is_following(&doc, "spotify:artist:other").is_err());
        }
        assert!(is_following(&json!({"data":{"artistUnion":{"uri":uri}}}), uri).is_err());
        assert!(require("spotify:album:a", "spotify:artist:").is_err());
    }

    #[test]
    fn station_uses_only_a_real_playlist() {
        let doc =
            json!({"mediaItems":[null,{"uri":"spotify:artist:a"},{"uri":"spotify:playlist:mix"}]});
        assert_eq!(station_uri(&doc).unwrap(), "spotify:playlist:mix");
        assert!(station_uri(&json!({"mediaItems":[{"uri":"spotify:playlist:a/b"}]})).is_err());
    }

    #[test]
    fn browse_maps_colours_titles_and_playlist_cards() {
        let g = tile(
            &json!({"uri":"spotify:page:abc","content":{"data":{"data":{"cardRepresentation":{
                "title":{"transformedLabel":"Rock"},"backgroundColor":{"hex":"#B0C3EA"},
                "artwork":{"sources":[{"url":"https://i.scdn.co/card","width":300}]}
            }}}}}),
        )
        .unwrap();
        assert_eq!(g.colour, "#b0c3ea");
        assert_eq!(g.name, "Rock");
        assert_eq!(g.image.as_deref(), Some("https://i.scdn.co/card"));
        assert_eq!(colour(&json!("DEEC00")), "#deec00");
        assert_eq!(colour(&json!("url(x)")), "#42465a");
        let card = json!({"content":{"data":{"uri":"spotify:playlist:rock","name":"Rock"}}});
        let s=shelf(&json!({"data":{"title":{"transformedLabel":"Essentials"}},"sectionItems":{"items":[card,card,null]}})).unwrap();
        assert_eq!(s.title, "Essentials");
        assert_eq!(s.playlists.len(), 1);
        assert!(shelf(&json!({"sectionItems":{"items":[]}})).is_none());
    }

    #[test]
    fn video_and_clip_hosts_are_checked_by_domain_and_format() {
        let uri = "spotify:track:a";
        let doc = |url: &str| json!({"data":{"trackUnion":{"canvas":{"url":url}}}});
        let good = "https://canvaz.scdn.co/x.mp4?token=sample";
        assert_eq!(canvas(&doc(good), uri).unwrap().as_deref(), Some(good));
        assert!(
            canvas(&json!({"data":{"trackUnion":{"canvas":null}}}), uri)
                .unwrap()
                .is_none()
        );
        assert!(canvas(&Value::Null, uri).is_err());
        for u in [
            "https://badscdn.co/c.mp4",
            "https://scdn.co.evil.org/c.mp4",
            "http://v.scdn.co/x.mp4",
            "https://user@v.scdn.co/x.mp4",
            "https://v.scdn.co/x.webm",
            "https://v.spotifycdn.com/x.mp4",
        ] {
            assert!(canvas(&doc(u), uri).unwrap().is_none());
        }
        assert!(clip(&json!({"url":"https://p.spotifycdn.com/c.m4a"})).is_some());
        assert!(clip(&json!({"url":"https://p.scdn.co/c.mp3","durationMs":180000})).is_none());
        assert!(clip(&json!({"url":"https://p.scdn.co/c.mp4"})).is_none());
    }

    #[test]
    fn previews_match_by_uri_even_when_rows_are_missing_or_reordered() {
        let track = |id: &str| {
            crate::state::parse_track(&json!({"uri":format!("spotify:track:{id}"),"name":id}))
                .unwrap()
        };
        let rows = json!([
            {"uri":"spotify:track:b","audioPreview":{"url":"https://p.scdn.co/mp3-preview/b?x=1","format":"MP3_96"}},
            {"uri":"spotify:track:c","audioPreview":{"url":"https://bad.example/c.mp3"}},
            {"uri":"spotify:track:a","audioPreview":{"url":"https://p.scdn.co/a.mp3"}}
        ]);
        let doc = json!({"props":{"pageProps":{"state":{"data":{"entity":{"trackList":rows}}}}}});
        let html = format!(r#"<script id="__NEXT_DATA__" type="application/json">{doc}</script>"#);
        let result =
            preview_list(&html, vec![track("a"), track("c"), track("b"), track("b")]).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].track.title, "a");
        assert!(result[1].clip.ends_with("/b?x=1"));
        assert!(preview_list("missing", vec![]).is_err());
    }

    #[test]
    fn here_only_identifies_this_instance_and_paused_devices_are_inactive() {
        let doc = json!({"devices":[{"id":"desk","name":"Marble","type":"computer","is_active":true},
            {"id":"desk"},{"id":"p","type":"Smartphone"},{"id":"box","type":"TV"},
            {"id":"readonly","is_restricted":true},{"id":null},{"id":HERE}]});
        let stopped = json!({"is_playing":false,"device":{"id":"desk"}});
        let mut rows = device_list(&doc, false, playing_on(&stopped)).unwrap();
        assert_eq!(rows.len(), 4);
        assert!(rows[0].here && !rows[1].here);
        assert!(rows.iter().all(|x| !x.active));
        assert!(matches!(rows[2].kind, DeviceKind::Phone));
        assert!(matches!(rows[3].kind, DeviceKind::Tv));
        rows = device_list(&doc, true, Some("desk")).unwrap();
        assert!(rows[0].active && !rows[1].active);
        assert!(device_list(&doc, false, Some("desk")).unwrap()[1].active);
        assert!(!valid_device("a&b"));
    }

    #[tokio::test]
    async fn fallback_reuses_the_list_and_obeys_429_across_reopens_without_leaking_devices() {
        use crate::auth::ExpirySource;
        let state = AppState::new(None, None);
        let mut identity = Identity {
            access_token: "test-account".into(),
            client_token: "test-client".into(),
            expires_at_ms: None,
            expiry_source: ExpirySource::SessionOnly,
            anonymous: false,
        };
        assert!(state.session().unwrap().signed_in(identity.clone()));
        let generation = state.session().unwrap().generation;
        // An invalid URL would fail if opening an idle picker attempted HTTP.
        assert!(
            device_menu(&state, false, true, "invalid")
                .await
                .unwrap()
                .is_none()
        );
        let rows = device_list(
            &json!({"devices":[{"id":"phone","name":"Phone"}]}),
            false,
            Some("phone"),
        )
        .unwrap();
        state.device_picker.lock().await.cached = Some(CachedDevices {
            generation,
            at: Instant::now(),
            rows,
        });
        let menu = device_menu(&state, false, true, "invalid")
            .await
            .unwrap()
            .unwrap();
        assert!(menu.devices[1].active);
        let mut picker = state.device_picker.lock().await;
        picker.cached.as_mut().unwrap().at -= Duration::from_secs(15);
        assert!(picker.cached(generation, false).is_none());
        let response = hyper::Response::builder()
            .status(429)
            .header("Retry-After", "57")
            .body("")
            .unwrap()
            .into();
        assert!(
            spotify_response(&state, &identity, response, Some(&mut picker))
                .await
                .is_err()
        );
        drop(picker);
        for _ in 0..3 {
            let menu = device_menu(&state, false, false, "invalid")
                .await
                .unwrap()
                .unwrap();
            assert!(matches!(menu.retry_seconds, Some(56..=57)));
            assert_eq!(menu.devices[1].id, "phone");
            assert!(!menu.devices[1].active);
        }
        identity.access_token = "other-test-account".into();
        assert!(state.session().unwrap().signed_in(identity));
        let menu = device_menu(&state, false, false, "invalid")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(menu.devices.len(), 1);
        assert!(menu.devices[0].here);
        assert!(state.playback_limit.check().is_ok());
    }

    #[test]
    fn the_queue_goes_along_but_files_stay_here() {
        let queue = |uris: &[&str]| uris.iter().map(|u| u.to_string()).collect::<Vec<_>>();
        assert!(playable(queue(&["blob:local", "spotify:track:a"])).is_err());
        assert_eq!(
            playable(queue(&["spotify:track:a", "blob:x", "spotify:episode:b"])).unwrap(),
            ["spotify:track:a", "spotify:episode:b"]
        );
        assert!(playable(vec![]).unwrap().is_empty());
        assert_eq!(
            playable(vec!["spotify:track:a".into(); 80]).unwrap().len(),
            50
        );
    }

    #[test]
    fn coming_back_picks_up_a_later_song_in_the_queue() {
        let uris = ["spotify:track:a".to_string(), "spotify:track:b".to_string()];
        let playing = |uri: &str| json!({"is_playing":true,"progress_ms":9000,"device":{"id":"phone"},"item":{"uri":uri}});
        let (device, spot) = take_over(&playing("spotify:track:b"), &uris)
            .unwrap()
            .unwrap();
        assert_eq!((device.as_str(), spot.position_ms), ("phone", 9000));
        assert_eq!(spot.uri, "spotify:track:b");
        assert!(take_over(&playing("spotify:track:other"), &uris).is_err());
        assert!(take_over(&Value::Null, &uris).unwrap().is_none());
    }
}
