//! Everything the requests to Spotify have in common: who is asking, what a refusal means and
//! how long lists are read. Playback has its own waits in `playback_limit`.
use futures_util::future::try_join_all;
use reqwest::{RequestBuilder, Response, StatusCode, header};
use serde_json::{Value, json};

use crate::{
    auth::Identity,
    error::{Error, Result},
    state::AppState,
};

const QUERIES: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";
/// How many pages of a long list are asked for together.
const AT_ONCE: usize = 3;

/// A question Spotify already knows. Only its name and the hash of its text are sent.
#[derive(Debug, PartialEq)]
pub struct Query {
    pub name: &'static str,
    pub hash: &'static str,
}

/// Names and hashes from Spotify's web player, build 702c8a60 (2026-12-28). When a page stops
/// loading, this is the first place to look.
macro_rules! queries {
    ($($id:ident = $name:literal $hash:literal;)*) => {
        $(pub const $id: Query = Query { name: $name, hash: $hash };)*
        #[cfg(test)]
        const ALL: &[Query] = &[$($id),*];
    };
}

queries! {
    SEARCH = "searchDesktop" "dd4baf2c2759133c5422531bda654eadd8363589991778e0496abb8b9d9a40bc";
    SEARCH_PODCASTS = "searchPodcasts" "0195d9f61b43606d490bca64c3456e3593528cea6cc05c7e822c7c42beed0f4e";
    SONGS = "decorateContextTracks" "383de00240775c39a6afe0b1055dc562b2a3930894201f9762f3fc32a74971c7";
    PROFILE = "profileAttributes" "08ffb4730af3746e04a8301396f20875dbbce10c75243803091a9274eacc8ac0";
    LIBRARY = "libraryV3" "83c39c86ce0bd2f045ba068154ef1bf7a75483951fa1c7f1bf28a77b9540f38c";
    LIKED_SONGS = "fetchLibraryTracks" "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240";
    SAVED = "areEntitiesInLibrary" "134337999233cc6fdd6b1e6dbf94841409f04a946c5c7b744b09ba0dfe5a85ed";
    PLAYLIST = "fetchPlaylist" "5c94045b048151be305a86df3e5c339309cbe07082e2f7975dbf14b055b06e6b";
    ALBUM = "getAlbum" "0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f";
    ARTIST = "queryArtistOverview" "1ac33ddab5d39a3a9c27802774e6d78b9405cc188c6f75aed007df2a32737c72";
    PODCAST = "queryShowMetadataV2" "7bf63b90dd8f0390e0973bf9ad40ee340732153ee45d942d251183aaa35d4714";
    EPISODES = "queryPodcastEpisodes" "3539d746cf882f3909660de40b4ef472b3f5893a0761d617c282541de5d412c5";
    CREDITS = "queryTrackCreditsGroupedModal" "c5ac6204bd7548b8c191923166af82bd119ae3ac6d775354d56ed0dbe54bba3d";
    COVER_VIDEO = "canvas" "575138ab27cd5c1b3e54da54d0a7cc8d85485402de26340c2145f0f6bb5e7a9f";
    BROWSE = "browseAll" "dbd8b55e09a58afc52eab438bc228ba28fd72ac2f2148c6c26354980e4579001";
    GENRE = "browsePage" "b59fec47e2f28e739e0932e3213132c4feea2d7b0c931872d7d636e83f9d4796";
    ARTIST_ALBUMS = "queryArtistDiscographyAlbums" "5e07d323febb57b4a56a42abbf781490e58764aa45feb6e3dc0591564fc56599";
    ARTIST_SINGLES = "queryArtistDiscographySingles" "5e07d323febb57b4a56a42abbf781490e58764aa45feb6e3dc0591564fc56599";
    ARTIST_COMPILATIONS = "queryArtistDiscographyCompilations" "5e07d323febb57b4a56a42abbf781490e58764aa45feb6e3dc0591564fc56599";
    SAVE = "addToLibrary" "896ebcb47815681340860d121cb5d494e157e2a78d3950385cd54e0393c67148";
    PLAYLIST_ADD = "addToPlaylist" "b907ad6b088d5bf7680fa81198996d58398c2d55dfcdf59fcc959e0be98a418a";
    PLAYLIST_REMOVE = "removeFromPlaylist" "b907ad6b088d5bf7680fa81198996d58398c2d55dfcdf59fcc959e0be98a418a";
    PLAYLIST_MOVE = "moveItemsInPlaylist" "b907ad6b088d5bf7680fa81198996d58398c2d55dfcdf59fcc959e0be98a418a";
    WHATS_NEW = "queryWhatsNewFeed" "d889c8c936ab192af8ced595427f5ba2acdf63478fdc0a181c8d477f8322630e";
    UNSAVE = "removeFromLibrary" "896ebcb47815681340860d121cb5d494e157e2a78d3950385cd54e0393c67148";
}

/// What Spotify's own services want to see on a request from the web player.
pub fn signed(request: RequestBuilder, identity: &Identity) -> RequestBuilder {
    request
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header(header::REFERER, "https://open.spotify.com/")
}

impl AppState {
    /// Ends the session if Spotify no longer accepts it. Other refusals are left to the caller.
    pub fn accepted(&self, identity: &Identity, response: Response) -> Result<Response> {
        if response.status() == StatusCode::UNAUTHORIZED {
            return Err(self.unauthorized(identity));
        }
        Ok(response)
    }

    pub async fn query(&self, query: &Query, variables: Value) -> Result<Value> {
        self.query_as(&self.identity()?, query, variables).await
    }

    /// For several requests that must all belong to the same sign-in.
    pub async fn query_as(
        &self,
        identity: &Identity,
        query: &Query,
        variables: Value,
    ) -> Result<Value> {
        let request = signed(self.http()?.post(QUERIES), identity)
            .header(header::ACCEPT, "application/json")
            .header(header::USER_AGENT, BROWSER)
            .header(header::CONTENT_TYPE, "application/json;charset=UTF-8")
            .json(&json!({
                "variables": variables,
                "operationName": query.name,
                "extensions": {"persistedQuery": {"version": 1, "sha256Hash": query.hash}}
            }));
        let response = self.accepted(identity, request.send().await?)?;
        match response.status() {
            status if status.is_success() => Ok(response.json().await?),
            StatusCode::TOO_MANY_REQUESTS => Err(Error::Network(
                "Spotify asked Marble to slow down (429). Wait a moment and try again.".into(),
            )),
            status => Err(Error::Network(format!(
                "Spotify {} returned {status}",
                query.name
            ))),
        }
    }
}

/// Where a long list goes on, and how long it is if Spotify said so.
#[derive(Debug, PartialEq)]
pub struct Next {
    pub offset: usize,
    pub total: Option<usize>,
}

/// Reads a long list in order. After a full first page, the rest are asked for a few at a time.
/// `read` takes in each page with its offset, and says where the next one starts.
pub async fn pages<F: Future<Output = Result<Value>>>(
    size: usize,
    request: impl Fn(usize) -> F,
    mut read: impl FnMut(Value, usize) -> Result<Option<Next>>,
) -> Result<()> {
    let mut offsets = vec![0];
    loop {
        let found = try_join_all(offsets.iter().map(|&offset| request(offset))).await?;
        let mut next = Next {
            offset: offsets[0],
            total: None,
        };
        let mut full = true;
        for (&offset, page) in offsets.iter().zip(found) {
            // A page came back short, so this one starts in the wrong place.
            if offset != next.offset {
                break;
            }
            match read(page, offset)? {
                Some(after) => next = after,
                None => return Ok(()),
            }
            full = next.offset == offset + size;
        }
        let ahead = if full { AT_ONCE } else { 1 };
        offsets = (0..ahead)
            .map(|i| next.offset + i * size)
            .filter(|&offset| offset == next.offset || next.total.is_some_and(|n| offset < n))
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use tauri::async_runtime::block_on;

    #[test]
    fn every_query_has_its_own_name_and_a_whole_hash() {
        let mut names = std::collections::HashSet::new();
        for query in ALL {
            assert!(names.insert(query.name), "{} is listed twice", query.name);
            assert_eq!(query.hash.len(), 64, "{}", query.name);
            assert!(query.hash.bytes().all(|b| b.is_ascii_hexdigit()));
        }
    }

    /// Reads a made-up list, and gives back its rows and the rounds of offsets asked for.
    fn read(total: usize, size: usize, short: Option<usize>, say: bool) -> (Vec<u64>, Vec<usize>) {
        let asked = RefCell::new(vec![]);
        let mut rows = vec![];
        block_on(pages(
            size,
            |offset| {
                asked.borrow_mut().push(offset);
                let size = if short == Some(offset) {
                    size - 1
                } else {
                    size
                };
                let page: Vec<_> = (offset..total.min(offset + size)).collect();
                std::future::ready(Ok(json!(page)))
            },
            |page, offset| {
                let page = page.as_array().unwrap();
                rows.extend(page.iter().filter_map(Value::as_u64));
                let end = offset + page.len();
                Ok((end < total).then_some(Next {
                    offset: end,
                    total: say.then_some(total),
                }))
            },
        ))
        .unwrap();
        (rows, asked.into_inner())
    }

    #[test]
    fn long_lists_keep_their_order_without_asking_for_more_than_there_is() {
        let all = |total: u64| (0..total).collect::<Vec<_>>();
        assert_eq!(read(0, 10, None, true), (vec![], vec![0]));
        assert_eq!(read(10, 10, None, true), (all(10), vec![0]));
        assert_eq!(read(45, 10, None, true), (all(45), vec![0, 10, 20, 30, 40]));
        // Without a total, a page past the end would be a wasted request.
        assert_eq!(read(25, 10, None, false), (all(25), vec![0, 10, 20]));
        // Nothing is skipped or repeated when a page comes back short.
        let (rows, asked) = read(45, 10, Some(10), true);
        assert_eq!(rows, all(45));
        assert_eq!(asked[4], 19);
    }

    #[test]
    fn a_failed_page_fails_the_list() {
        let result = block_on(pages(
            1,
            |offset| async move {
                if offset < 2 {
                    Ok(json!([offset]))
                } else {
                    Err(Error::Network("down".into()))
                }
            },
            |_, offset| {
                Ok(Some(Next {
                    offset: offset + 1,
                    total: Some(4),
                }))
            },
        ));
        assert!(result.is_err());
    }
}
