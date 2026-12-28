use tauri::State;

use crate::{
    error::{Error, Result},
    models::Track,
    state::{AppState, catalog_uri, parse_track},
};

#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String) -> Result<Vec<Track>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.len() > 200 {
        return Err(Error::InvalidInput("search query is too long"));
    }
    state.search_tracks(query).await
}

/// The songs behind these links, in the same order. Any that can't be played are left out.
#[tauri::command]
pub async fn songs(state: State<'_, AppState>, uris: Vec<String>) -> Result<Vec<Track>> {
    if uris.is_empty()
        || uris.len() > 50
        || !uris.iter().all(|uri| catalog_uri(uri, "spotify:track:"))
    {
        return Err(Error::InvalidInput("Those aren’t Spotify songs."));
    }
    let answer = state
        .pathfinder(
            "decorateContextTracks",
            "383de00240775c39a6afe0b1055dc562b2a3930894201f9762f3fc32a74971c7",
            serde_json::json!({ "uris": uris }),
        )
        .await?;
    let found: Vec<_> = answer
        .pointer("/data/tracks")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| Error::Other("Spotify returned an unexpected answer.".into()))?
        .iter()
        .filter_map(parse_track)
        .collect();
    Ok(uris
        .iter()
        .filter_map(|uri| found.iter().find(|track| &track.uri == uri).cloned())
        .collect())
}
