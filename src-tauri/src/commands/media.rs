use reqwest::StatusCode;
use serde::Serialize;
use tauri::{State, WebviewWindow};

use crate::{
    auth::Identity,
    error::{Error, Result},
    playback_limit::{PlaybackLimit, Stage},
    spotify::signed,
    state::AppState,
};

const SPCLIENT: &str = "https://spclient.wg.spotify.com";
const SEEKTABLES: &str = "https://seektables.spotifycdn.com/v1/seektable";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSource {
    /// For FairPlay on a Mac, which reads a playlist by itself.
    playlist_url: Option<String>,
    /// For Widevine elsewhere, where Marble loads the pieces.
    segments: Option<Segments>,
    file_id: String,
    /// How long the audio links last, when they say so.
    lasts_ms: Option<u64>,
}

/// Where a protected song's audio is. Matches `Segments` in types.ts.
#[derive(Debug, PartialEq, Serialize)]
pub struct Segments {
    urls: Vec<String>,
    pssh: String,
    start: u64,
    timescale: u64,
    /// Each one's size in bytes and its length in `timescale` units.
    segments: Vec<(u64, u64)>,
}

#[derive(Debug, Clone, Copy, Default, serde::Deserialize)]
pub enum Quality {
    #[default]
    Automatic,
    Low,
    Normal,
    High,
}

#[tauri::command(async)]
pub async fn resolve_media(
    window: WebviewWindow,
    state: State<'_, AppState>,
    uri: String,
    quality: Option<Quality>,
) -> Result<MediaSource> {
    ensure_main_window(&window)?;
    state.playback_limit.check()?;
    let id = uri
        .strip_prefix("spotify:track:")
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()))
        .ok_or(Error::InvalidInput("only Spotify tracks can be played"))?;
    let identity = state.identity()?;

    #[cfg(target_os = "macos")]
    let format = "file_ids_mp4_cbcs";
    #[cfg(not(target_os = "macos"))]
    let format = "file_ids_mp4";

    let http = state.http()?;
    let request = http.get(format!(
        "{SPCLIENT}/track-playback/v1/media/spotify:track:{id}?manifestFileFormat={format}"
    ));
    let request = signed(request, &identity).header("Accept", "application/json");
    let response = look_up(&state.playback_limit, Stage::Media, request).await?;
    let response = state.accepted(&identity, response)?;
    if !response.status().is_success() {
        return Err(lookup_failed("media", response.status()));
    }
    let body: serde_json::Value = response.json().await?;
    let file_id = select_track_file(&body, &uri, format, quality.unwrap_or_default())?;
    state.playback_limit.check()?;
    if !cfg!(target_os = "macos") {
        let segments = find_segments(&state, &http, &identity, &file_id).await?;
        let lasts = links_last(&segments.urls.join("\n"), unix_now());
        log_links(lasts);
        return Ok(MediaSource {
            playlist_url: None,
            segments: Some(segments),
            file_id,
            lasts_ms: lasts.map(|seconds| seconds * 1000),
        });
    }
    let request = http.get(format!(
        "{SPCLIENT}/sneaktables/v2/hls/1/{file_id}/audio.m3u8"
    ));
    let request = signed(request, &identity).header("Accept", "application/vnd.apple.mpegurl");
    let response = look_up(&state.playback_limit, Stage::Manifest, request).await?;
    let response = state.accepted(&identity, response)?;
    if !response.status().is_success() {
        return Err(lookup_failed("manifest", response.status()));
    }
    let base = response.url().clone();
    let manifest = response.text().await?;
    if manifest.len() > 2_000_000 || !manifest.starts_with("#EXTM3U") {
        return Err(Error::Other(
            "Spotify returned an invalid media manifest".into(),
        ));
    }
    let playlist = adapt_manifest(&manifest, &file_id, &base);
    let lasts = links_last(&playlist, unix_now());
    log_links(lasts);
    Ok(MediaSource {
        playlist_url: Some(crate::playlist::serve(playlist).await?),
        segments: None,
        file_id,
        lasts_ms: lasts.map(|seconds| seconds * 1000),
    })
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

fn log_links(lasts: Option<u64>) {
    crate::debug::log(&match lasts {
        Some(seconds) => format!("Audio links last {} minutes", seconds / 60),
        None => "Audio links don't say how long they last".into(),
    });
}

async fn find_segments(
    state: &AppState,
    http: &reqwest::Client,
    identity: &Identity,
    file_id: &str,
) -> Result<Segments> {
    let address = signed(
        http.get(format!(
            "{SPCLIENT}/storage-resolve/files/audio/interactive/{file_id}?alt=json"
        )),
        identity,
    );
    // The index is public, so it's asked for without the account.
    let index = http.get(format!("{SEEKTABLES}/{file_id}"));
    let limit = &state.playback_limit;
    let (address, index) = futures_util::future::join(
        look_up(limit, Stage::Manifest, address),
        look_up(limit, Stage::Manifest, index),
    )
    .await;
    let (address, index) = (state.accepted(identity, address?)?, index?);
    for (what, response) in [("audio address", &address), ("audio index", &index)] {
        if !response.status().is_success() {
            return Err(lookup_failed(what, response.status()));
        }
    }
    read_segments(&address.json().await?, &index.json().await?)
        .ok_or_else(|| Error::Other("Spotify returned an unexpected audio index.".into()))
}

fn read_segments(address: &serde_json::Value, index: &serde_json::Value) -> Option<Segments> {
    let urls: Vec<_> = address["cdnurl"]
        .as_array()?
        .iter()
        .filter_map(|url| url.as_str())
        .filter(|url| url.starts_with("https://"))
        .map(str::to_owned)
        .collect();
    let segments = index["segments"]
        .as_array()?
        .iter()
        .map(|part| {
            let above_zero = |name: &str| part[name].as_u64().filter(|n| *n > 0);
            Some((above_zero("size")?, above_zero("duration")?))
        })
        .collect::<Option<Vec<_>>>()?;
    let found = Segments {
        urls,
        pssh: index["pssh"]["widevine"].as_str()?.to_owned(),
        start: index["offset"].as_u64()?,
        timescale: index["timescale"].as_u64()?,
        segments,
    };
    let usable = index["seektableVersion"] == 2
        && found.start > 0
        && found.timescale > 0
        && !found.urls.is_empty()
        && !found.segments.is_empty();
    usable.then_some(found)
}

/// The copy protection a license is for.
#[derive(Clone, Copy)]
enum Protection {
    FairPlay,
    Widevine,
}

impl Protection {
    fn name(self) -> &'static str {
        match self {
            Self::FairPlay => "FairPlay",
            Self::Widevine => "Widevine",
        }
    }

    fn route(self) -> &'static str {
        match self {
            Self::FairPlay => "fairplay-license",
            Self::Widevine => "widevine-license",
        }
    }
}

#[tauri::command(async)]
pub async fn fairplay_certificate(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Vec<u8>> {
    certificate(window, state, Protection::FairPlay).await
}

#[tauri::command(async)]
pub async fn widevine_certificate(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Vec<u8>> {
    certificate(window, state, Protection::Widevine).await
}

#[tauri::command(async)]
pub async fn fairplay_license(
    window: WebviewWindow,
    state: State<'_, AppState>,
    challenge: Vec<u8>,
) -> Result<Vec<u8>> {
    license(window, state, Protection::FairPlay, challenge).await
}

#[tauri::command(async)]
pub async fn widevine_license(
    window: WebviewWindow,
    state: State<'_, AppState>,
    challenge: Vec<u8>,
) -> Result<Vec<u8>> {
    license(window, state, Protection::Widevine, challenge).await
}

async fn certificate(
    window: WebviewWindow,
    state: State<'_, AppState>,
    protection: Protection,
) -> Result<Vec<u8>> {
    ensure_main_window(&window)?;
    state.playback_limit.check()?;
    let identity = state.identity()?;
    let request = state.http()?.get(format!(
        "{SPCLIENT}/{}/v1/application-certificate",
        protection.route()
    ));
    let response = signed(request, &identity).send().await?;
    let response = state
        .playback_limit
        .observe(Stage::Certificate, response)
        .await?;
    let response = state.accepted(&identity, response)?;
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify {} certificate returned {}",
            protection.name(),
            response.status()
        )));
    }
    Ok(response.bytes().await?.to_vec())
}

fn audio_license_request(
    client: &reqwest::Client,
    protection: Protection,
    challenge: Vec<u8>,
) -> reqwest::RequestBuilder {
    let request = client.post(format!(
        "{SPCLIENT}/{}/v1/audio/license",
        protection.route()
    ));
    match protection {
        Protection::FairPlay => request.query(&[("assetId", "hex")]),
        Protection::Widevine => request,
    }
    .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
    .body(challenge)
}

async fn license(
    window: WebviewWindow,
    state: State<'_, AppState>,
    protection: Protection,
    challenge: Vec<u8>,
) -> Result<Vec<u8>> {
    let name = protection.name();
    ensure_main_window(&window)?;
    let revision = state.playback_limit.begin_license()?;
    crate::debug::log(&format!("{name} license requested"));
    if challenge.is_empty() || challenge.len() > 1_000_000 {
        return Err(Error::InvalidInput("invalid license challenge"));
    }
    let size = challenge.len();
    let identity = state.identity()?;
    let request = audio_license_request(&state.http()?, protection, challenge);
    let response = signed(request, &identity).send().await.inspect_err(|_| {
        crate::debug::log(&format!(
            "{name} license request failed before HTTP response"
        ))
    })?;
    state.playback_limit.unlock_sent(size, &response);
    let response = state
        .playback_limit
        .observe_after(Stage::License, response, Some(revision))
        .await?;
    let response = state.accepted(&identity, response)?;
    if response.status() == StatusCode::FORBIDDEN {
        return Err(Error::Network("Spotify denied playback (403). Check whether this track plays in Spotify with the same account.".into()));
    }
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify {name} license returned {}",
            response.status()
        )));
    }
    Ok(response.bytes().await?.to_vec())
}

/// Whether Spotify's own server failed, which is usually over a moment later.
fn stumbled(status: StatusCode) -> bool {
    matches!(status.as_u16(), 500 | 502 | 504)
}

/// Looks something up, and once more if Spotify's server stumbles. Lookups only:
/// Spotify counts unlocks, so those are never repeated.
async fn look_up(
    limit: &PlaybackLimit,
    stage: Stage,
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response> {
    let again = request.try_clone();
    let response = limit.observe(stage, request.send().await?).await?;
    let Some(again) = again.filter(|_| stumbled(response.status())) else {
        return Ok(response);
    };
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    limit.check()?;
    limit.observe(stage, again.send().await?).await
}

fn lookup_failed(what: &str, status: StatusCode) -> Error {
    Error::Network(if status.is_server_error() {
        format!(
            "Spotify’s server had a problem ({}). Press Play to try again.",
            status.as_u16()
        )
    } else {
        format!("Spotify {what} lookup returned {status}")
    })
}

fn ensure_main_window(window: &WebviewWindow) -> Result<()> {
    if window.label() != "main" {
        return Err(Error::InvalidInput("media requests must come from Marble"));
    }
    Ok(())
}

// This endpoint is queried for one song at a time. Spotify can return a
// regional replacement under another URI alongside a separate music video.
fn select_track_file(
    response: &serde_json::Value,
    uri: &str,
    format: &str,
    quality: Quality,
) -> Result<String> {
    let media = response
        .get("media")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| Error::Other("Spotify returned an unexpected media response.".into()))?;
    let entry = if let Some(entry) = media.get(uri) {
        entry
    } else {
        let mut alternatives = media.iter().filter(|(key, value)| {
            key.strip_prefix("spotify:track:")
                .is_some_and(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
                && value["item"].is_object()
                && value["item"]["track_type"] != "VIDEO"
        });
        let Some((_, entry)) = alternatives.next() else {
            crate::debug::log("Media lookup: requested track absent, no audio replacement");
            return Err(Error::TrackUnavailable(
                "Spotify did not offer this track for playback.",
            ));
        };
        if alternatives.next().is_some() {
            crate::debug::log("Media lookup: ambiguous track replacements");
            return Err(Error::TrackUnavailable(
                "Spotify returned multiple possible versions of this track.",
            ));
        }
        crate::debug::log("Media lookup: using the single regional replacement");
        entry
    };
    audio_file_id(entry, format, quality).ok_or_else(|| {
        let files = entry["item"]["manifest"][format]
            .as_array()
            .map_or(0, Vec::len);
        crate::debug::log(&format!(
            "Media lookup: no supported audio among {files} files"
        ));
        Error::TrackUnavailable("Spotify didn’t offer a compatible audio version of this track.")
    })
}

fn audio_file_id(entry: &serde_json::Value, format: &str, quality: Quality) -> Option<String> {
    if entry
        .pointer("/item/track_type")
        .and_then(|kind| kind.as_str())
        == Some("VIDEO")
    {
        return None;
    }
    entry
        .pointer(&format!("/item/manifest/{format}"))?
        .as_array()?
        .iter()
        .filter_map(|file| {
            if file
                .get("track_type")
                .and_then(|kind| kind.as_str())
                .is_some_and(|kind| !kind.is_empty() && kind != "AUDIO")
            {
                return None;
            }
            let id = file.get("file_id")?.as_str()?;
            if !is_hex_id(id) {
                return None;
            }
            let rate = file
                .get("bitrate")
                .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
                .filter(|rate| *rate > 0)
                .unwrap_or(u64::MAX);
            Some((rate, id))
        })
        // Only rank compatible renditions Spotify actually offered. Unknown rates come last.
        .min_by_key(|&(rate, _)| {
            let rank = match quality {
                Quality::Automatic | Quality::Normal => (rate != 128_000, rate),
                Quality::Low => (false, rate),
                Quality::High => (false, u64::MAX - rate),
            };
            (rate == u64::MAX, rank)
        })
        .map(|(_, id)| id.to_owned())
}

// Signed links carry the time they stop working, in seconds since 1970, like
// "exp=1798300000". The soonest one in the playlist counts.
fn links_last(playlist: &str, now: u64) -> Option<u64> {
    playlist
        .lines()
        .filter(|line| line.contains("://"))
        .filter_map(|line| {
            let (_, query) = line.split_once('?')?;
            query
                .split(|c: char| !c.is_ascii_digit())
                .filter(|digits| digits.len() == 10)
                .filter_map(|digits| digits.parse::<u64>().ok())
                .find(|time| (now..now + 7 * 24 * 60 * 60).contains(time))
        })
        .min()
        .map(|time| time - now)
}

fn is_hex_id(id: &str) -> bool {
    !id.is_empty() && id.len() % 2 == 0 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn adapt_manifest(manifest: &str, file_id: &str, base: &reqwest::Url) -> String {
    manifest
        .lines()
        .map(|line| {
            if line.starts_with("#EXT-X-KEY:") {
                return format!(
                    "#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://{}\",KEYFORMATVERSIONS=\"1\",KEYFORMAT=\"com.apple.streamingkeydelivery\"",
                    file_id.to_ascii_lowercase()
                );
            }
            if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
                if let Some((before, value)) = rest.split_once("URI=\"")
                    && let Some((uri, after)) = value.split_once('"')
                    && let Ok(url) = base.join(uri)
                {
                    return format!("#EXT-X-MAP:{before}URI=\"{url}\"{after}");
                }
            }
            if line.is_empty() || line.starts_with('#') {
                return line.to_string();
            }
            base.join(line)
                .map(|url| url.to_string())
                .unwrap_or_else(|_| line.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Answers each request with the next status, and says how many it got.
    async fn look_up_with(statuses: &'static [u16]) -> (Result<u16>, usize) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = asked.clone();
        let serving = tokio::spawn(async move {
            for status in statuses {
                let (mut stream, _) = server.accept().await.unwrap();
                let _ = stream.read(&mut [0; 2048]).await;
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            }
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let result = look_up(&PlaybackLimit::new(None), Stage::Media, client.get(url)).await;
        serving.abort();
        let asked = asked.load(std::sync::atomic::Ordering::SeqCst);
        (result.map(|response| response.status().as_u16()), asked)
    }

    #[test]
    fn looks_up_once_more_only_when_spotifys_server_stumbles() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let (result, asked) = look_up_with(&[502, 200]).await;
                assert_eq!((result.ok(), asked), (Some(200), 2));
                let (result, asked) = look_up_with(&[502, 502, 200]).await;
                assert_eq!((result.ok(), asked), (Some(502), 2));
                // Being refused or not found isn't a hiccup.
                let (result, asked) = look_up_with(&[429, 200]).await;
                assert!(matches!(result, Err(Error::PlaybackLimited { .. })));
                assert_eq!(asked, 1);
                let (result, asked) = look_up_with(&[404, 200]).await;
                assert_eq!((result.ok(), asked), (Some(404), 1));
            });
    }

    #[test]
    fn reads_how_long_audio_links_last() {
        let now = 1_798_300_000;
        let playlist =
            |query: &str| format!("#EXTM3U\n#EXTINF:9,\nhttps://cdn.test/a/1.mp4{query}\n");
        assert_eq!(
            links_last(&playlist("?__token__=exp=1798303600~hmac=ab12"), now),
            Some(3600)
        );
        assert_eq!(
            links_last(&playlist("?verify=1798300060-abc"), now),
            Some(60)
        );
        assert_eq!(
            links_last(
                &(playlist("?1798309000_x") + &playlist("?1798301000_x")),
                now
            ),
            Some(1000)
        );
        // Without a time, or with one that has passed, nothing is assumed.
        for query in ["", "?id=1234567890", "?exp=1798299999", "?exp=17983036001"] {
            assert_eq!(links_last(&playlist(query), now), None);
        }
    }

    fn resolve_track_file(response: &serde_json::Value, uri: &str, format: &str) -> Result<String> {
        select_track_file(response, uri, format, Quality::Automatic)
    }

    #[test]
    fn resolves_track_audio_and_ignores_video_entries() {
        let response = serde_json::json!({
            "media": {
                "spotify:track:abc": {
                    "item": {
                        "track_type": "AUDIO",
                        "manifest": {
                            "file_ids_mp4_cbcs": [
                                { "file_id": "0011aabb", "track_type": "AUDIO" }
                            ]
                        }
                    }
                },
                "spotify:track:video": {
                    "item": {
                        "track_type": "VIDEO",
                        "manifest": {
                            "file_ids_mp4_cbcs": [{ "file_id": "deadbeef" }]
                        }
                    }
                }
            }
        });
        assert_eq!(
            resolve_track_file(&response, "spotify:track:abc", "file_ids_mp4_cbcs").ok(),
            Some("0011aabb".into())
        );
        assert!(resolve_track_file(&response, "spotify:track:video", "file_ids_mp4_cbcs").is_err());
        assert!(
            resolve_track_file(&response, "spotify:track:missing", "file_ids_mp4_cbcs").is_err()
        );
    }

    #[test]
    fn handles_relinked_audio_without_selecting_a_video_or_guessing_between_tracks() {
        let requested = "spotify:track:0000000000000000000000";
        let audio = serde_json::json!({"item":{"track_type":"AUDIO","manifest":{
            "audio":[{"file_id":"aabb","track_type":"","bitrate":128000}]
        }}});
        let mut response = serde_json::json!({"media":{
            "spotify:track:1111111111111111111111": audio,
            "spotify:track:2222222222222222222222": {"item":{"track_type":"VIDEO"}}
        }});
        assert_eq!(
            resolve_track_file(&response, requested, "audio").unwrap(),
            "aabb"
        );
        response["media"]["spotify:track:3333333333333333333333"] = audio;
        assert!(matches!(
            resolve_track_file(&response, requested, "audio"),
            Err(Error::TrackUnavailable(_))
        ));
        response["media"][requested] = serde_json::json!({"item":{"manifest":{}}});
        assert!(matches!(
            resolve_track_file(&response, requested, "audio"),
            Err(Error::TrackUnavailable(_))
        ));
        assert!(matches!(
            resolve_track_file(&serde_json::Value::Null, requested, "audio"),
            Err(Error::Other(_))
        ));
    }

    #[test]
    fn requests_audio_license_from_the_specific_route() {
        let request =
            audio_license_request(&reqwest::Client::new(), Protection::FairPlay, vec![1, 2, 3])
                .build()
                .unwrap();
        assert_eq!(request.method(), reqwest::Method::POST);
        assert_eq!(request.url().path(), "/fairplay-license/v1/audio/license");
        assert_eq!(request.url().query(), Some("assetId=hex"));
        assert_eq!(
            request.headers()["content-type"],
            "application/octet-stream"
        );
        assert_eq!(
            request.body().unwrap().as_bytes(),
            Some([1, 2, 3].as_slice())
        );
    }

    #[test]
    fn requests_a_widevine_license_without_a_fairplay_asset() {
        let request =
            audio_license_request(&reqwest::Client::new(), Protection::Widevine, vec![1, 2, 3])
                .build()
                .unwrap();
        assert_eq!(request.method(), reqwest::Method::POST);
        assert_eq!(request.url().path(), "/widevine-license/v1/audio/license");
        assert_eq!(request.url().query(), None);
    }

    #[test]
    fn reads_where_a_songs_segments_are() {
        let address = serde_json::json!({
            "result": "CDN", "cdnurl": ["https://a.test/1", "http://b.test/1", "https://c.test/1"]
        });
        let index = serde_json::json!({
            "seektableVersion": 2, "offset": 1234, "timescale": 44100,
            "pssh": {"widevine": "AAAA", "playready": "BBBB"},
            "segments": [{"size": 5000, "duration": 441000}, {"size": 100, "duration": 2048}]
        });
        let found = read_segments(&address, &index).unwrap();
        assert_eq!(found.urls, ["https://a.test/1", "https://c.test/1"]);
        assert_eq!((found.pssh.as_str(), found.start), ("AAAA", 1234));
        assert_eq!(found.segments, [(5000, 441000), (100, 2048)]);

        for (name, bad) in [
            ("seektableVersion", serde_json::json!(3)),
            ("offset", serde_json::json!(0)),
            ("timescale", serde_json::json!(0)),
            ("pssh", serde_json::json!({"playready": "BBBB"})),
            ("segments", serde_json::json!([])),
            ("segments", serde_json::json!([{"size": 0, "duration": 1}])),
        ] {
            let mut index = index.clone();
            index[name] = bad;
            assert_eq!(read_segments(&address, &index), None, "{name}");
        }
        assert_eq!(
            read_segments(&serde_json::json!({"cdnurl": []}), &index),
            None
        );
    }

    #[test]
    fn prefers_128_kbps_over_lower_and_higher_rates() {
        let response = serde_json::json!({"media": {"spotify:track:test": {"item": {
            "manifest": {"audio": [
                {"file_id":"abcd", "bitrate":256000},
                {"file_id":"1122", "bitrate":96000},
                {"file_id":"dead", "bitrate":64000, "track_type":"VIDEO"},
                {"file_id":"invalid", "bitrate":1},
                {"file_id":"aabb", "bitrate":"128000"},
                {"file_id":"ffff"}
            ]}
        }}}});
        for (quality, id) in [
            (Quality::Low, "1122"),
            (Quality::Normal, "aabb"),
            (Quality::High, "abcd"),
        ] {
            assert_eq!(
                select_track_file(&response, "spotify:track:test", "audio", quality).unwrap(),
                id
            );
        }
        assert_eq!(
            resolve_track_file(&response, "spotify:track:test", "audio")
                .ok()
                .as_deref(),
            Some("aabb")
        );
    }

    #[test]
    fn rewrites_hls_keys_for_fairplay_and_resolves_segment_urls() {
        let base = reqwest::Url::parse("https://cdn.example/path/audio.m3u8").unwrap();
        let manifest = "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"widevine\"\n#EXT-X-MAP:URI=\"init.mp4\"\nsegment.ts";
        let result = adapt_manifest(manifest, "AABB", &base);
        assert!(result.contains("URI=\"skd://aabb\""));
        assert!(result.contains("https://cdn.example/path/segment.ts"));
        assert!(result.contains("https://cdn.example/path/init.mp4"));
    }

    #[test]
    fn rejects_malformed_media_file_ids() {
        assert!(is_hex_id("00ff"));
        assert!(!is_hex_id("xyz"));
        assert!(!is_hex_id("abc"));
    }
}
