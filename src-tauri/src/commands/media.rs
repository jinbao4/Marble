use reqwest::StatusCode;
use std::{
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};
use serde::Serialize;
use tauri::{State, WebviewWindow};

use crate::{
    error::{Error, Result},
    playback_limit::{PlaybackLimit, Stage},
    state::AppState,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSource {
    playlist_url: String,
    file_id: String,
    /// How long the audio links last, when they say so.
    lasts_ms: Option<u64>,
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

    let request = state
        .http()?
        .get(format!(
            "https://spclient.wg.spotify.com/track-playback/v1/media/spotify:track:{id}?manifestFileFormat={format}"
        ))
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Accept", "application/json")
        .header("Referer", "https://open.spotify.com/");
    let response = look_up(&state.playback_limit, Stage::Media, request).await?;
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(state.unauthorized(&identity));
    }
    if !response.status().is_success() {
        return Err(lookup_failed("media", response.status()));
    }
    let body: serde_json::Value = response.json().await?;
    let file_id = select_track_file(&body, &uri, format, quality.unwrap_or_default())?;
    state.playback_limit.check()?;
    let request = state
        .http()?
        .get(format!(
            "https://spclient.wg.spotify.com/sneaktables/v2/hls/1/{file_id}/audio.m3u8"
        ))
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Accept", "application/vnd.apple.mpegurl")
        .header("Referer", "https://open.spotify.com/");
    let response = look_up(&state.playback_limit, Stage::Manifest, request).await?;
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(state.unauthorized(&identity));
    }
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
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let lasts = links_last(&playlist, now);
    crate::debug::log(&match lasts {
        Some(seconds) => format!("Audio links last {} minutes", seconds / 60),
        None => "Audio links don't say how long they last".into(),
    });
    Ok(MediaSource {
        playlist_url: crate::playlist::serve(playlist).await?,
        file_id,
        lasts_ms: lasts.map(|seconds| seconds * 1000),
    })
}

#[tauri::command(async)]
pub async fn fairplay_certificate(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Vec<u8>> {
    ensure_main_window(&window)?;
    let identity = state.identity()?;
    if let Some(certificate) = cached_certificate() {
        return Ok(certificate);
    }
    state.playback_limit.check()?;
    let response = state
        .http()?
        .get("https://spclient.wg.spotify.com/fairplay-license/v1/application-certificate")
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await?;
    let response = state
        .playback_limit
        .observe(Stage::Certificate, response)
        .await?;
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(state.unauthorized(&identity));
    }
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify FairPlay certificate returned {}",
            response.status()
        )));
    }
    let certificate = response.bytes().await?.to_vec();
    remember_certificate(&certificate);
    Ok(certificate)
}

fn audio_license_request(client: &reqwest::Client, challenge: Vec<u8>) -> reqwest::RequestBuilder {
    client
        .post("https://spclient.wg.spotify.com/fairplay-license/v1/audio/license")
        .query(&[("assetId", "hex")])
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(challenge)
}

#[tauri::command(async)]
pub async fn fairplay_license(
    window: WebviewWindow,
    state: State<'_, AppState>,
    challenge: Vec<u8>,
) -> Result<Vec<u8>> {
    ensure_main_window(&window)?;
    let revision = state.playback_limit.begin_license()?;
    crate::debug::log("FairPlay license requested");
    if challenge.is_empty() || challenge.len() > 1_000_000 {
        return Err(Error::InvalidInput("invalid FairPlay license challenge"));
    }
    let size = challenge.len();
    let identity = state.identity()?;
    let response = audio_license_request(&state.http()?, challenge)
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await
        .inspect_err(|_| {
            crate::debug::log("FairPlay license request failed before HTTP response")
        })?;
    state.playback_limit.unlock_sent(size, &response);
    let response = state
        .playback_limit
        .observe_after(Stage::License, response, Some(revision))
        .await?;
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(state.unauthorized(&identity));
    }
    if response.status() == StatusCode::BAD_REQUEST {
        // The challenge was built from the cached certificate; if Spotify
        // has rotated it, this is where that shows. Drop the cached copy so
        // the next unlock fetches a fresh one instead of reusing a stale one.
        forget_certificate();
    }
    if response.status() == StatusCode::FORBIDDEN {
        return Err(Error::Network("Spotify denied playback (403). Check whether this track plays in Spotify with the same account.".into()));
    }
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify FairPlay license returned {}",
            response.status()
        )));
    }
    Ok(response.bytes().await?.to_vec())
}

/// How long a fetched FairPlay certificate is reused before asking again.
///
/// The certificate is the application's, not the song's: every unlock used
/// to fetch the same bytes again, and each fetch is one more request that
/// can be refused (issue #3). Half a day is far inside a FairPlay
/// certificate's life, and a license refused as a bad request drops the
/// cached copy, so a rotated certificate is picked up on the next try
/// instead of failing until the TTL runs out.
const CERTIFICATE_TTL: Duration = Duration::from_secs(12 * 60 * 60);

static CERTIFICATE: Mutex<Option<(Instant, Vec<u8>)>> = Mutex::new(None);

fn certificate_fresh(stored: Instant, now: Instant) -> bool {
    now.checked_duration_since(stored)
        .is_some_and(|age| age < CERTIFICATE_TTL)
}

fn cached_certificate() -> Option<Vec<u8>> {
    let mut cache = CERTIFICATE.lock().ok()?;
    match cache.as_ref() {
        Some((stored, bytes)) if certificate_fresh(*stored, Instant::now()) => {
            Some(bytes.clone())
        }
        Some(_) => {
            *cache = None;
            None
        }
        None => None,
    }
}

fn remember_certificate(bytes: &[u8]) {
    if let Ok(mut cache) = CERTIFICATE.lock() {
        *cache = Some((Instant::now(), bytes.to_vec()));
    }
}

fn forget_certificate() {
    if let Ok(mut cache) = CERTIFICATE.lock() {
        *cache = None;
    }
}

/// How many times a metadata lookup is tried before giving up.
const LOOKUP_ATTEMPTS: u32 = 3;

/// The wait before retrying a stumbled lookup: 600ms, then 1.2s, doubling
/// up to a 5s ceiling. The first wait is the one Marble always used; the
/// point is that a second stumble waits longer instead of asking again at
/// the same rate that just failed.
fn backoff_base(attempt: u32) -> Duration {
    Duration::from_millis(600_u64.saturating_mul(1_u64 << attempt.min(3)))
        .min(Duration::from_secs(5))
}

/// [`backoff_base`] plus up to 250ms of jitter, so retries from several
/// lookups that stumbled together do not all land at the same instant.
fn backoff_delay(attempt: u32) -> Duration {
    let jitter = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|since| u64::from(since.subsec_nanos()) % 250)
        .unwrap_or(0);
    backoff_base(attempt) + Duration::from_millis(jitter)
}

/// Whether Spotify's own server failed, which is usually over a moment later.
fn stumbled(status: StatusCode) -> bool {
    matches!(status.as_u16(), 500 | 502 | 504)
}

/// Looks something up, retrying with backoff if Spotify's server stumbles
/// or the request never lands. Lookups only: Spotify counts unlocks, so
/// those are never repeated, and a 429 is never retried either — `observe`
/// turns it into the wait the player already honours.
async fn look_up(
    limit: &PlaybackLimit,
    stage: Stage,
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response> {
    let mut request = request;
    let mut attempt = 0;
    loop {
        let again = request.try_clone();
        let last = attempt + 1 >= LOOKUP_ATTEMPTS;
        match request.send().await {
            Ok(response) => {
                let response = limit.observe(stage, response).await?;
                let Some(next) = again.filter(|_| !last && stumbled(response.status())) else {
                    return Ok(response);
                };
                request = next;
            }
            Err(error) => {
                let Some(next) = again.filter(|_| !last) else {
                    return Err(error.into());
                };
                request = next;
            }
        }
        tokio::time::sleep(backoff_delay(attempt)).await;
        limit.check()?;
        attempt += 1;
    }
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
    fn looks_up_again_only_when_spotifys_server_stumbles() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let (result, asked) = look_up_with(&[502, 200]).await;
                assert_eq!((result.ok(), asked), (Some(200), 2));
                let (result, asked) = look_up_with(&[502, 502, 200]).await;
                assert_eq!((result.ok(), asked), (Some(200), 3));
                let (result, asked) = look_up_with(&[502, 502, 502, 200]).await;
                assert_eq!((result.ok(), asked), (Some(502), 3));
                // Being refused or not found isn't a hiccup.
                let (result, asked) = look_up_with(&[429, 200]).await;
                assert!(matches!(result, Err(Error::PlaybackLimited { .. })));
                assert_eq!(asked, 1);
                let (result, asked) = look_up_with(&[404, 200]).await;
                assert_eq!((result.ok(), asked), (Some(404), 1));
            });
    }

    #[test]
    fn backs_off_longer_after_each_stumble() {
        assert_eq!(backoff_base(0), Duration::from_millis(600));
        assert_eq!(backoff_base(1), Duration::from_millis(1_200));
        assert_eq!(backoff_base(2), Duration::from_millis(2_400));
        assert_eq!(backoff_base(9), Duration::from_secs(5));
        let delay = backoff_delay(1);
        assert!(delay >= backoff_base(1));
        assert!(delay < backoff_base(1) + Duration::from_millis(250));
    }

    #[test]
    fn reuses_a_certificate_until_it_is_old_or_forgotten() {
        let stored = Instant::now();
        assert!(certificate_fresh(stored, stored));
        assert!(certificate_fresh(
            stored,
            stored + CERTIFICATE_TTL - Duration::from_secs(1)
        ));
        assert!(!certificate_fresh(stored, stored + CERTIFICATE_TTL));

        forget_certificate();
        assert_eq!(cached_certificate(), None);
        remember_certificate(b"certificate");
        assert_eq!(cached_certificate(), Some(b"certificate".to_vec()));
        forget_certificate();
        assert_eq!(cached_certificate(), None);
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
        let request = audio_license_request(&reqwest::Client::new(), vec![1, 2, 3])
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
