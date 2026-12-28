//! Changes to the listener's own playlists. A change is never sent twice: Spotify may have
//! made it even when its answer got lost, and a second try would add the songs again.
use serde_json::{Value, json};
use tauri::State;

use super::library::{playlist, valid_playlist};
use crate::{
    auth::Identity,
    error::{Error, Result},
    models::Playlist,
    spotify::{self, Query, signed},
    state::{AppState, catalog_uri},
};

const LISTS: &str = "https://spclient.wg.spotify.com/playlist/v2";
/// What Spotify's own player sends at once.
const AT_ONCE: usize = 100;
const LONGEST_NAME: usize = 100;

fn own(uri: &str) -> Result<()> {
    if valid_playlist(uri) {
        return Ok(());
    }
    Err(Error::InvalidInput("Expected a Spotify playlist."))
}

fn clean_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(Error::InvalidInput(
            "A playlist name needs 1 to 100 characters.",
        ));
    }
    Ok(name)
}

fn check_songs(tracks: &[String]) -> Result<()> {
    if tracks
        .iter()
        .all(|uri| catalog_uri(uri, "spotify:track:") || catalog_uri(uri, "spotify:episode:"))
    {
        return Ok(());
    }
    Err(Error::InvalidInput("Only Spotify songs can be added."))
}

/// Errors can come back with a 200.
fn accepted(answer: &Value) -> Result<()> {
    let refused = answer["errors"]
        .as_array()
        .is_some_and(|errors| !errors.is_empty());
    let failed = answer["data"].as_object().is_some_and(|data| {
        data.values().any(|change| {
            change["__typename"]
                .as_str()
                .is_some_and(|name| name.ends_with("Error"))
        })
    });
    if refused || failed {
        return Err(Error::Other(
            "Spotify didn’t accept this change to the playlist.".into(),
        ));
    }
    Ok(())
}

async fn change(state: &AppState, query: &Query, variables: Value) -> Result<()> {
    accepted(&state.query(query, variables).await?)
}

async fn add(state: &AppState, uri: &str, tracks: &[String]) -> Result<()> {
    for some in tracks.chunks(AT_ONCE) {
        change(
            state,
            &spotify::PLAYLIST_ADD,
            json!({"playlistUri": uri, "playlistItemUris": some, "interactionId": null,
                "newPosition": {"moveType": "BOTTOM_OF_PLAYLIST", "fromUid": null}}),
        )
        .await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn add_to_playlist(
    state: State<'_, AppState>,
    uri: String,
    tracks: Vec<String>,
) -> Result<()> {
    own(&uri)?;
    check_songs(&tracks)?;
    add(&state, &uri, &tracks).await
}

/// `uids` name the rows, since a playlist can hold the same song twice.
#[tauri::command]
pub async fn remove_from_playlist(
    state: State<'_, AppState>,
    uri: String,
    uids: Vec<String>,
) -> Result<()> {
    own(&uri)?;
    change(
        &state,
        &spotify::PLAYLIST_REMOVE,
        json!({"playlistUri": uri, "uids": uids}),
    )
    .await
}

/// Puts a row right after another one, or first when there is no `after`.
#[tauri::command]
pub async fn move_in_playlist(
    state: State<'_, AppState>,
    uri: String,
    uid: String,
    after: Option<String>,
) -> Result<()> {
    own(&uri)?;
    let position = match after {
        Some(after) => json!({"moveType": "AFTER_UID", "fromUid": after}),
        None => json!({"moveType": "TOP_OF_PLAYLIST", "fromUid": null}),
    };
    change(
        &state,
        &spotify::PLAYLIST_MOVE,
        json!({"playlistUri": uri, "uids": [uid], "newPosition": position}),
    )
    .await
}

fn delta(op: Value) -> Value {
    json!({"ops": [op], "info": {"source": {"client": "WEBPLAYER"}}})
}

fn changes(op: Value) -> Value {
    json!({"deltas": [delta(op)], "wantResultingRevisions": false, "wantSyncResult": false,
        "nonces": []})
}

fn naming(name: &str) -> Value {
    json!({"kind": "UPDATE_LIST_ATTRIBUTES", "updateListAttributes": {"newAttributes": {
        "values": {"name": name, "formatAttributes": [], "pictureSize": []}, "noValue": []}}})
}

fn shelving(uri: &str, now_ms: u128) -> Value {
    json!({"kind": "ADD", "add": {"addFirst": true, "items": [{"uri": uri, "attributes": {
        "timestamp": now_ms.to_string(), "formatAttributes": [], "availableSignals": []}}]}})
}

async fn post(state: &AppState, identity: &Identity, path: &str, body: Value) -> Result<Value> {
    let request = signed(state.http()?.post(format!("{LISTS}{path}")), identity)
        .header("Accept", "application/json")
        .json(&body);
    let response = state.accepted(identity, request.send().await?)?;
    match response.status() {
        status if status.is_success() => Ok(response.json().await.unwrap_or(Value::Null)),
        reqwest::StatusCode::TOO_MANY_REQUESTS => Err(Error::Network(
            "Spotify asked Marble to slow down (429). Wait a moment and try again.".into(),
        )),
        reqwest::StatusCode::FORBIDDEN => Err(Error::Other(
            "Spotify says this playlist isn’t yours to change.".into(),
        )),
        status => Err(Error::Network(format!(
            "Spotify returned {status} for this playlist."
        ))),
    }
}

/// Makes a private playlist at the top of the library, with `tracks` in it.
#[tauri::command]
pub async fn create_playlist(
    state: State<'_, AppState>,
    name: String,
    tracks: Vec<String>,
) -> Result<Playlist> {
    let name = clean_name(&name)?;
    check_songs(&tracks)?;
    let identity = state.identity()?;
    let profile = state
        .query_as(&identity, &spotify::PROFILE, json!({}))
        .await?;
    let account = profile
        .pointer("/data/me/profile/username")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| Error::Other("Spotify profile unavailable.".into()))?;
    let mut shelf = reqwest::Url::parse(LISTS).expect("fixed Spotify URL");
    shelf
        .path_segments_mut()
        .expect("has a path")
        .extend(["user", account, "rootlist", "changes"]);
    let shelf = shelf.as_str()[LISTS.len()..].to_owned();

    let made = post(
        &state,
        &identity,
        "/playlist?base-permission=BLOCKED",
        delta(naming(name)),
    )
    .await?;
    let made = playlist(&json!({"uri": made["uri"], "name": name}))
        .ok_or_else(|| Error::Other("Spotify didn’t make the playlist.".into()))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis());
    post(&state, &identity, &shelf, changes(shelving(&made.uri, now))).await?;
    add(&state, &made.uri, &tracks).await.map_err(|error| {
        crate::debug::log(&format!("New playlist stayed empty: {error:?}"));
        Error::Other(
            "The playlist was made, but the songs couldn’t be added. Try adding them again.".into(),
        )
    })?;
    Ok(Playlist {
        editable: true,
        ..made
    })
}

#[tauri::command]
pub async fn rename_playlist(state: State<'_, AppState>, uri: String, name: String) -> Result<()> {
    own(&uri)?;
    let id = uri.rsplit(':').next().unwrap_or_default();
    let body = changes(naming(clean_name(&name)?));
    post(
        &state,
        &state.identity()?,
        &format!("/playlist/{id}/changes"),
        body,
    )
    .await
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_inside_a_good_answer_is_still_a_refusal() {
        assert!(
            accepted(
                &json!({"data":{"addItemsToPlaylist":{"__typename":"AddItemsToPlaylistPayload"}}})
            )
            .is_ok()
        );
        assert!(accepted(&json!({"data":{"addItemsToPlaylist":null}})).is_ok());
        assert!(
            accepted(&json!({"data":{"addItemsToPlaylist":{"__typename":"GenericError"}}}))
                .is_err()
        );
        assert!(accepted(&json!({"data":null,"errors":[{"message":"no"}]})).is_err());
    }

    #[test]
    fn only_real_songs_playlists_and_names_are_sent() {
        assert!(check_songs(&["spotify:track:abc".into(), "spotify:episode:abc".into()]).is_ok());
        assert!(check_songs(&["spotify:track:abc".into(), "local:/song.mp3".into()]).is_err());
        assert!(own("spotify:collection:tracks").is_err());
        assert!(own("spotify:playlist:abc/../x").is_err());
        assert_eq!(clean_name("  Gym ").unwrap(), "Gym");
        assert!(clean_name("   ").is_err());
        assert!(clean_name(&"é".repeat(100)).is_ok());
        assert!(clean_name(&"é".repeat(101)).is_err());
    }

    #[test]
    fn list_changes_look_like_the_web_players() {
        let shelf = changes(shelving("spotify:playlist:abc", 12));
        let op = &shelf["deltas"][0]["ops"][0];
        assert_eq!(op["kind"], "ADD");
        assert_eq!(op["add"]["items"][0]["attributes"]["timestamp"], "12");
        assert_eq!(shelf["deltas"][0]["info"]["source"]["client"], "WEBPLAYER");
        assert!(shelf.get("baseRevision").is_none());
        let name = delta(naming("Gym"));
        assert_eq!(
            name["ops"][0]["updateListAttributes"]["newAttributes"]["values"]["name"],
            "Gym"
        );
    }
}
