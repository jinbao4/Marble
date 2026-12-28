//! Liked Songs belongs to the signed-in listener and has no ordinary playlist ID.
use serde_json::{Value, json};
use tauri::State;

use super::library::PlaylistDetail;
use crate::{
    error::{Error, Result},
    models::{Playlist, Track},
    state::{AppState, catalog_uri, parse_track},
};

pub const URI: &str = "spotify:collection:tracks";
const PAGE: usize = 50;
const TRACKS: &str = "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240";
const EDIT: &str = "896ebcb47815681340860d121cb5d494e157e2a78d3950385cd54e0393c67148";
const SAVED: &str = "134337999233cc6fdd6b1e6dbf94841409f04a946c5c7b744b09ba0dfe5a85ed";

pub fn playlist() -> Playlist {
    Playlist {
        uri: URI.into(),
        name: "Liked Songs".into(),
        description: String::new(),
        image: Some("/liked-songs.svg".into()),
        folders: Vec::new(),
    }
}

pub async fn detail(state: &AppState) -> Result<PlaylistDetail> {
    // Keep all pages tied to the same sign-in even if the user switches accounts.
    let identity = state.identity()?;
    let tracks = load(|offset| {
        state.pathfinder_as(
            &identity,
            "fetchLibraryTracks",
            TRACKS,
            json!({"offset":offset, "limit":PAGE}),
        )
    })
    .await?;
    Ok(PlaylistDetail {
        playlist: playlist(),
        tracks,
    })
}

fn song(item: &Value) -> Option<Track> {
    let wrapper = &item["track"];
    let data = &wrapper["data"];
    if data["uri"].as_str().is_some_and(|id| !id.is_empty()) {
        return parse_track(data);
    }
    let mut data = data.as_object()?.clone();
    data.insert(
        "uri".into(),
        Value::String(wrapper["_uri"].as_str()?.into()),
    );
    parse_track(&Value::Object(data))
}

async fn load<F: Future<Output = Result<Value>>>(
    request: impl Fn(usize) -> F,
) -> Result<Vec<Track>> {
    let mut offset = 0;
    let mut tracks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut previous = None;
    loop {
        let response = request(offset).await?;
        let page = &response["data"]["me"]["library"]["tracks"];
        let items = page["items"]
            .as_array()
            .ok_or_else(|| Error::Other("Spotify couldn’t load Liked Songs.".into()))?;
        let total = page["totalCount"].as_u64();
        if previous.as_ref() == Some(&page["items"])
            || page["pagingInfo"]["offset"]
                .as_u64()
                .is_some_and(|n| n != offset as u64)
        {
            return Err(Error::Other(
                "Spotify repeated a page of Liked Songs. Please refresh.".into(),
            ));
        }
        tracks.extend(
            items
                .iter()
                .filter_map(song)
                .filter(|t| seen.insert(t.uri.clone())),
        );
        // A missing or unavailable row still occupies a position in the collection.
        offset += items.len();
        if total.map_or(items.len() < PAGE, |count| offset as u64 >= count) {
            return Ok(tracks);
        }
        if items.is_empty() {
            return Err(Error::Other(
                "Spotify returned an incomplete list of Liked Songs.".into(),
            ));
        }
        previous = Some(page["items"].clone());
    }
}

#[tauri::command]
pub async fn set_track_liked(state: State<'_, AppState>, uri: String, liked: bool) -> Result<()> {
    if !catalog_uri(&uri, "spotify:track:") {
        return Err(Error::InvalidInput("Only Spotify songs can be liked."));
    }
    set_saved(&state, &uri, liked).await
}

#[derive(Debug, PartialEq)]
enum Edit {
    Confirmed,
    Verify,
    UnknownOperation,
}

fn check_edit(result: &Value, op: &str) -> Result<Edit> {
    if !result["error"].is_null() && result["error"] != false {
        return Err(Error::Other("Spotify declined this library change.".into()));
    }
    let errors = result["errors"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if !errors.is_empty() {
        // Only an unknown query with no data proves the mutation never ran.
        if result["data"].is_null()
            && errors.iter().all(|e| {
                e["extensions"]["code"] == "PERSISTED_QUERY_NOT_FOUND"
                    || e["message"] == "PersistedQueryNotFound"
            })
        {
            return Ok(Edit::UnknownOperation);
        }
        return Err(Error::Other(
            "Spotify rejected this library change. Refresh your library to check its status."
                .into(),
        ));
    }
    let data = &result["data"];
    let change = data
        .get(op)
        .or_else(|| data["me"]["library"].get(op))
        .or_else(|| data["library"].get(op));
    let Some(change) = change else {
        return Ok(Edit::Verify);
    };
    let error = &change["error"];
    if change == false
        || change["success"] == false
        || (!error.is_null() && error != false && error != "")
        || change["errors"]
            .as_array()
            .is_some_and(|errs| !errs.is_empty())
    {
        return Err(Error::Other("Spotify declined this library change.".into()));
    }
    if change == true || change["success"] == true {
        return Ok(Edit::Confirmed);
    }
    // Missing or differently named fields do not tell us whether the write took effect.
    Ok(Edit::Verify)
}

/// Spotify accepted the change without an error, so only a clear "no" fails it.
fn verify_membership(result: &Value, wanted: bool) -> Result<()> {
    match result.pointer("/data/lookup/0/data/saved") {
        Some(Value::Bool(actual)) if *actual != wanted => Err(Error::Other(
            "Spotify still shows the previous library status. Refresh your library.".into(),
        )),
        _ => Ok(()),
    }
}

pub(super) async fn set_saved(state: &AppState, uri: &str, saved: bool) -> Result<()> {
    let identity = state.identity()?;
    let op = if saved {
        "addToLibrary"
    } else {
        "removeFromLibrary"
    };
    let result = state
        .pathfinder_as(&identity, op, EDIT, json!({"libraryItemUris":[uri]}))
        .await?;
    match check_edit(&result, op)? {
        Edit::Confirmed => return Ok(()),
        // Spotify's own player asks here too. The public API is quick to answer 429.
        Edit::Verify => {
            return match state
                .pathfinder_as(
                    &identity,
                    "areEntitiesInLibrary",
                    SAVED,
                    json!({"uris":[uri]}),
                )
                .await
            {
                Ok(reply) => verify_membership(&reply, saved),
                Err(_) => Ok(()),
            };
        }
        Edit::UnknownOperation => {}
    }
    let method = if saved {
        reqwest::Method::PUT
    } else {
        reqwest::Method::DELETE
    };
    let reply = state
        .http()?
        .request(method, "https://api.spotify.com/v1/me/library")
        .header("Content-Length", "0")
        .bearer_auth(&identity.access_token)
        .query(&[("uris", uri)])
        .send()
        .await?;
    match reply.status() {
        reqwest::StatusCode::UNAUTHORIZED => Err(state.unauthorized(&identity)),
        reqwest::StatusCode::FORBIDDEN => Err(Error::Other(
            "Spotify denied library access. Check Liked Songs or the artist page in Spotify."
                .into(),
        )),
        reqwest::StatusCode::TOO_MANY_REQUESTS => Err(Error::Network(
            "Spotify is rate limiting library requests (429). Please wait before trying again."
                .into(),
        )),
        status if !status.is_success() => Err(Error::Network(format!(
            "Spotify returned {status} for this library change."
        ))),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::ready;
    use tauri::async_runtime::block_on;

    fn row(id: &str) -> Value {
        json!({"track":{"_uri":format!("spotify:track:{id}"),"data":{
            "name":id, "trackDuration":{"totalMilliseconds":5000},
            "artists":{"items":[{"uri":"spotify:artist:A","profile":{"name":"Singer"}}]},
            "albumOfTrack":{"uri":"spotify:album:X","name":"Record"}
        }}})
    }
    fn response(items: Vec<Value>, total: Option<usize>) -> Value {
        json!({"data":{"me":{"library":{"tracks":{"totalCount":total,"items":items}}}}})
    }

    #[test]
    fn restores_wrapper_uris_and_counts_every_row_in_source_order() {
        let tracks = block_on(load(|offset| {
            let rows = match offset {
                0 => {
                    let mut unavailable = row("blocked");
                    unavailable["track"]["data"]["playability"] = json!({"playable":false});
                    vec![row("new"), Value::Null, unavailable]
                }
                3 => {
                    let mut old = row("old");
                    old["track"]["data"]["uri"] = json!("spotify:track:canonical");
                    vec![row("new"), old]
                }
                _ => panic!("unexpected offset"),
            };
            ready(Ok(response(rows, Some(5))))
        }))
        .unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].uri, "spotify:track:new");
        assert_eq!(tracks[1].uri, "spotify:track:canonical");
        assert_eq!(tracks[0].duration_ms, 5000);
        assert_eq!(tracks[0].artists[0].uri, "spotify:artist:A");
        assert_eq!(tracks[0].album_uri.as_deref(), Some("spotify:album:X"));
    }

    #[test]
    fn no_total_uses_short_page_and_empty_is_distinct_from_failure() {
        let tracks = block_on(load(|offset| {
            ready(Ok(response(
                match offset {
                    0 => (0..PAGE).map(|i| row(&i.to_string())).collect(),
                    PAGE => vec![row("last")],
                    _ => panic!("unexpected offset"),
                },
                None,
            )))
        }))
        .unwrap();
        assert_eq!(tracks.len(), PAGE + 1);
        assert!(
            block_on(load(|_| ready(Ok(response(vec![], None)))))
                .unwrap()
                .is_empty()
        );
        assert!(block_on(load(|_| ready(Ok(json!({"errors":[{}]}))))).is_err());
        assert!(block_on(load(|_| ready(Ok(response(vec![row("repeat")], Some(3)))))).is_err());
    }

    #[test]
    fn mutations_require_confirmation_from_spotify() {
        for op in ["addToLibrary", "removeFromLibrary"] {
            assert!(check_edit(&json!({"data":{(op):{"success":true}}}), op).is_ok());
            assert_eq!(
                check_edit(&json!({"data":{(op):null}}), op).unwrap(),
                Edit::Verify
            );
            assert_eq!(
                check_edit(
                    &json!({"data":{"me":{"library":{(op):{"success":true,"error":false}}}}}),
                    op
                )
                .unwrap(),
                Edit::Confirmed
            );
            assert_eq!(
                check_edit(&json!({"data":{"anotherKey":{"opaque":true}}}), op).unwrap(),
                Edit::Verify
            );
            assert_eq!(
                check_edit(
                    &json!({"errors":[{"message":"PersistedQueryNotFound"}]}),
                    op
                )
                .unwrap(),
                Edit::UnknownOperation
            );
            assert!(check_edit(&json!({"errors":[{"message":"rate limit"}]}), op).is_err());
            assert!(check_edit(&json!({"data":{(op):false}}), op).is_err());
            assert!(check_edit(&json!({"error":{"status":403},"data":{(op):true}}), op).is_err());
            assert!(check_edit(&json!({"data":{(op):{}},"errors":[{}]}), op).is_err());
        }
    }

    #[test]
    fn ambiguous_writes_are_checked_against_actual_membership() {
        for saved in [true, false] {
            let reply = |on: bool| json!({"data":{"lookup":[{"data":{"saved":on}}]}});
            assert!(verify_membership(&reply(saved), saved).is_ok());
            assert!(verify_membership(&reply(!saved), saved).is_err());
            assert!(verify_membership(&json!({"data":{"lookup":[]}}), saved).is_ok());
        }
    }
}
