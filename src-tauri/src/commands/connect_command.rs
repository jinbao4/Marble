//! What another Spotify app asked Marble to do. Only the parts Marble acts on are read.
//! Message shapes: docs/connect.md.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use serde_json::Value;

use super::connect::{field, fields, number_field};
use crate::state::catalog_uri;

const MOST_SONGS: usize = 500;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Play {
    /// The playlist, album or artist it was picked from.
    pub context: Option<String>,
    /// Its songs, when the other app sent them.
    pub tracks: Vec<String>,
    pub uri: Option<String>,
    pub index: Option<u64>,
    pub queued: Vec<String>,
    pub position_ms: u64,
    pub paused: bool,
    pub shuffle: Option<bool>,
    pub repeat: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Play(Play),
    /// Marble was picked as the device while nothing was playing.
    Here,
    Pause,
    Resume,
    Next {
        uri: Option<String>,
    },
    Previous,
    #[serde(rename_all = "camelCase")]
    Seek {
        position_ms: u64,
    },
    Shuffle {
        on: bool,
    },
    Repeat {
        on: bool,
    },
    Queue {
        uri: String,
    },
}

fn song(uri: &str) -> Option<String> {
    (catalog_uri(uri, "spotify:track:") && uri.len() == "spotify:track:".len() + 22)
        .then(|| uri.to_owned())
}

fn context(uri: &str) -> Option<String> {
    let fits = uri.starts_with("spotify:")
        && uri.len() <= 200
        && uri
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":-_.%".contains(&b));
    fits.then(|| uri.to_owned())
}

/// Spotify's song IDs are 16 bytes written in base 62.
fn song_from_bytes(gid: &[u8]) -> Option<String> {
    const DIGITS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut n = u128::from_be_bytes(gid.try_into().ok()?);
    let mut id = [b'0'; 22];
    for digit in id.iter_mut().rev() {
        *digit = DIGITS[(n % 62) as usize];
        n /= 62;
    }
    Some(format!("spotify:track:{}", std::str::from_utf8(&id).ok()?))
}

/// A ContextTrack: uri=1, gid=3.
fn sent_song(track: &[u8]) -> Option<String> {
    field(track, 1)
        .and_then(|uri| std::str::from_utf8(uri).ok())
        .and_then(song)
        .or_else(|| song_from_bytes(field(track, 3)?))
}

/// Moving the music here from another device. `data` is a TransferState:
/// options=1, playback=2, current_session=3, queue=4.
fn transfer(data: &[u8], now_ms: u64) -> Option<Play> {
    let playback = field(data, 2)?;
    let uri = sent_song(field(playback, 5)?)?;
    let paused = number_field(playback, 4) == Some(1);
    let mut position_ms = number_field(playback, 2).unwrap_or(0);
    // The position is from when it was sent. A clock that's far out isn't used.
    let since = now_ms.saturating_sub(number_field(playback, 1).unwrap_or(now_ms));
    if !paused && since < 60_000 {
        position_ms += since;
    }
    let from = field(data, 3).and_then(|session| field(session, 2));
    let tracks = from
        .map(|from| {
            fields(from, 5)
                .into_iter()
                .flat_map(|page| fields(page, 4))
                .filter_map(sent_song)
                .take(MOST_SONGS)
                .collect()
        })
        .unwrap_or_default();
    let options = field(data, 1);
    Some(Play {
        context: from
            .and_then(|from| field(from, 1))
            .and_then(|uri| std::str::from_utf8(uri).ok())
            .and_then(context),
        tracks,
        uri: Some(uri),
        index: None,
        queued: field(data, 4)
            .map(|queue| {
                fields(queue, 1)
                    .into_iter()
                    .filter_map(sent_song)
                    .take(MOST_SONGS)
                    .collect()
            })
            .unwrap_or_default(),
        position_ms,
        paused,
        // Fields that are false are left out, so a missing one means off.
        shuffle: options.map(|o| number_field(o, 1) == Some(1)),
        repeat: options.map(|o| number_field(o, 2) == Some(1)),
    })
}

fn play(command: &Value) -> Option<Play> {
    let from = &command["context"];
    let options = &command["options"];
    let skip_to = &options["skip_to"];
    let tracks: Vec<_> = from["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|page| page["tracks"].as_array().into_iter().flatten())
        .filter_map(|track| song(track["uri"].as_str()?))
        .take(MOST_SONGS)
        .collect();
    let context = from["uri"].as_str().and_then(context);
    let uri = skip_to["track_uri"].as_str().and_then(song);
    if context.is_none() && uri.is_none() && tracks.is_empty() {
        return None;
    }
    let choices = &options["player_options_override"];
    Some(Play {
        context,
        tracks,
        uri,
        index: skip_to["track_index"].as_u64(),
        queued: vec![],
        position_ms: options["seek_to"].as_u64().unwrap_or(0),
        paused: options["initially_paused"] == true,
        shuffle: choices["shuffling_context"].as_bool(),
        repeat: choices["repeating_context"].as_bool(),
    })
}

/// None is something Marble can't do, and the other app is told so.
pub fn parse(command: &Value, now_ms: u64) -> Option<Command> {
    let on = || command["value"].as_bool();
    Some(match command["endpoint"].as_str()? {
        "transfer" => {
            let data = STANDARD
                .decode(command["data"].as_str().unwrap_or_default())
                .ok()?;
            let song = field(&data, 2).and_then(|playback| field(playback, 5));
            if song.is_none_or(<[u8]>::is_empty) {
                Command::Here
            } else {
                Command::Play(transfer(&data, now_ms)?)
            }
        }
        "play" => Command::Play(play(command)?),
        "pause" => Command::Pause,
        "resume" => Command::Resume,
        "skip_next" => Command::Next {
            uri: command["track"]["uri"].as_str().and_then(song),
        },
        "skip_prev" => Command::Previous,
        "seek_to" => Command::Seek {
            position_ms: command["value"]
                .as_u64()
                .or_else(|| command["position"].as_u64())?,
        },
        "set_shuffling_context" => Command::Shuffle { on: on()? },
        "set_repeating_context" => Command::Repeat { on: on()? },
        "add_to_queue" => Command::Queue {
            uri: song(command["track"]["uri"].as_str()?)?,
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::connect::{bytes, number};
    use super::*;
    use serde_json::json;

    const SONG: &str = "spotify:track:1234567890123456789012";
    const OTHER: &str = "spotify:track:abcdefghijabcdefghijab";

    #[test]
    fn a_song_picked_from_a_playlist_keeps_its_place_and_options() {
        let command = json!({"endpoint":"play",
            "context":{"uri":"spotify:playlist:abc","pages":[{"tracks":[{"uri":SONG},{"uri":"spotify:episode:x"},{"uri":OTHER}]}]},
            "options":{"skip_to":{"track_uri":OTHER,"track_index":1},"seek_to":4000,
                "player_options_override":{"shuffling_context":true}}});
        assert_eq!(
            parse(&command, 0),
            Some(Command::Play(Play {
                context: Some("spotify:playlist:abc".into()),
                tracks: vec![SONG.into(), OTHER.into()],
                uri: Some(OTHER.into()),
                index: Some(1),
                position_ms: 4000,
                shuffle: Some(true),
                ..Default::default()
            }))
        );
    }

    #[test]
    fn moving_the_music_here_reads_the_song_place_and_queue() {
        let ids = |uri: &str| {
            let mut track = vec![];
            bytes(&mut track, 1, uri.as_bytes());
            track
        };
        let mut playback = vec![];
        number(&mut playback, 1, 10_000);
        number(&mut playback, 2, 30_000);
        // The song itself comes as raw bytes.
        let mut gid = vec![];
        bytes(&mut gid, 3, &[0xff; 16]);
        bytes(&mut playback, 5, &gid);
        let mut page = vec![];
        bytes(&mut page, 4, &ids(SONG));
        bytes(&mut page, 4, &ids(OTHER));
        let mut from = vec![];
        bytes(&mut from, 1, b"spotify:album:abc");
        bytes(&mut from, 5, &page);
        let mut session = vec![];
        bytes(&mut session, 2, &from);
        let mut options = vec![];
        number(&mut options, 2, 1);
        let mut queue = vec![];
        bytes(&mut queue, 1, &ids(OTHER));
        let mut data = vec![];
        for (n, part) in [&options, &playback, &session, &queue].iter().enumerate() {
            bytes(&mut data, n as u64 + 1, part);
        }
        let command = json!({"endpoint":"transfer","data":STANDARD.encode(&data)});
        let Some(Command::Play(play)) = parse(&command, 12_500) else {
            panic!("not read");
        };
        assert_eq!(play.uri.unwrap(), "spotify:track:7N42dgm5tFLK9N8MT7fHC7");
        assert_eq!(play.context.unwrap(), "spotify:album:abc");
        assert_eq!(play.tracks, [SONG, OTHER]);
        assert_eq!(play.queued, [OTHER]);
        assert_eq!(play.position_ms, 32_500);
        assert_eq!((play.shuffle, play.repeat), (Some(false), Some(true)));
        assert!(!play.paused);
    }

    #[test]
    fn unknown_or_damaged_commands_are_refused() {
        for command in [
            json!({"endpoint":"set_queue"}),
            json!({"endpoint":"play","context":{}}),
            json!({"endpoint":"play","context":{"uri":"https://example.com/<x>"}}),
            json!({"endpoint":"transfer","data":"%%%"}),
            json!({"endpoint":"add_to_queue","track":{"uri":"file:///etc/passwd"}}),
            json!({"endpoint":"seek_to"}),
            json!({}),
        ] {
            assert_eq!(parse(&command, 0), None, "{command}");
        }
        assert_eq!(
            parse(&json!({"endpoint":"transfer","data":""}), 0),
            Some(Command::Here)
        );
        assert_eq!(
            serde_json::to_value(parse(&json!({"endpoint":"seek_to","value":9}), 0)).unwrap(),
            json!({"action":"seek","positionMs":9})
        );
    }
}
