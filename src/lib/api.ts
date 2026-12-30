import { Channel, convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { songType } from "./localFiles.svelte";
import type { Quality } from "./preferences.svelte";
import type { AlbumDetail, AppError, ArtistDetail, Credits, Device, EpisodePage, Genre, GenrePage, Library, Lyrics, Music, NewRelease, NowPlaying, Playlist, Podcast, Preview, Saved, SearchResults, Segments, Track } from "./types";

export const signIn = () => invoke<void>("sign_in");

export const signOut = () => invoke<void>("sign_out");

export const spotifyProfile = () => invoke<{ name: string; image: string | null; account: string | null }>("spotify_profile");
export const openSpotifyAccount = () => invoke<void>("open_spotify_account");

export const authStatus = () => invoke<boolean>("auth_status");

export type UnlockUsage = { count: number; hours: number; saved: boolean };
export const unlockUsage = () => invoke<UnlockUsage>("unlock_usage");

export const nowPlaying = () => invoke<NowPlaying | null>("now_playing");

export const connectUpdate = (sequence: number, enabled: boolean, reconnect: boolean, playback: import("./connect").Playback | null) =>
	invoke<boolean>("connect_update", { sequence, enabled, reconnect, playback });
export const songs = (uris: string[]) => invoke<Track[]>("songs", { uris });

export const resolveMedia = (uri: string, quality: Quality) =>
	invoke<{ playlistUrl?: string | null; segments?: Segments | null; fileId: string; lastsMs?: number | null }>("resolve_media", { uri, quality });

export const fairplayCertificate = () => invoke<number[]>("fairplay_certificate");

export const fairplayLicense = (challenge: Uint8Array) =>
	invoke<number[]>("fairplay_license", { challenge: Array.from(challenge) });

export const widevineCertificate = () => invoke<number[]>("widevine_certificate");

export const widevineLicense = (challenge: Uint8Array) =>
	invoke<number[]>("widevine_license", { challenge: Array.from(challenge) });

export const getLyrics = ({ uri, title, artist, album, durationMs }: Track) =>
	uri.startsWith("blob:") || uri.startsWith("spotify:episode:") ? Promise.resolve(null) : invoke<Lyrics | null>("get_lyrics", { title, artist, album, durationMs });

export const search = (query: string) => invoke<SearchResults>("search", { query });

export const playlistTracks = (uri: string) =>
	invoke<{ playlist: Playlist; tracks: Track[] }>("playlist_tracks", { uri });
export const addToPlaylist = (uri: string, tracks: string[]) => invoke<void>("add_to_playlist", { uri, tracks });
export const removeFromPlaylist = (uri: string, uids: string[]) => invoke<void>("remove_from_playlist", { uri, uids });
export const moveInPlaylist = (uri: string, uid: string, after: string | null) => invoke<void>("move_in_playlist", { uri, uid, after });
export const createPlaylist = (name: string, tracks: string[]) => invoke<Playlist>("create_playlist", { name, tracks });
export const renamePlaylist = (uri: string, name: string) => invoke<void>("rename_playlist", { uri, name });
export const library = () => invoke<Library>("library");
export const newReleases = () => invoke<NewRelease[]>("new_releases");

export const setTrackLiked = (uri: string, liked: boolean) => invoke<void>("set_track_liked", { uri, liked });
export const searchPodcasts = (query: string) => invoke<Podcast[]>("search_podcasts", { query });
export const podcast = (uri: string) => invoke<Podcast>("podcast", { uri });
export const podcastEpisodes = (uri: string, offset: number) => invoke<EpisodePage>("podcast_episodes", { uri, offset });
export const resolveEpisode = ({ uri, album, artist, title }: Track) =>
	invoke<string>("resolve_episode", { uri, show: album, publisher: artist, title });
export const downloads = () => (desktop() ? invoke<Saved[]>("downloads") : Promise.resolve([]));
/** Answers null if it was stopped. */
export function downloadEpisode(episode: Track, onprogress: (done: number) => void) {
	const progress = new Channel<number>();
	progress.onmessage = onprogress;
	return invoke<Saved | null>("download_episode", { episode, progress });
}
export const removeDownload = (uri: string) => invoke<void>("remove_download", { uri });
type FolderSong = Omit<Track, "artwork"> & { cover: boolean };
/** Covers come straight from the files, when they're on screen. */
function own(found: { folder: string; songs: FolderSong[] } | null): Music | null {
	return found && {
		folder: found.folder,
		songs: found.songs.map(({ cover, ...song }) => ({
			...song, artwork: cover ? convertFileSrc(song.uri.replace("marble:song:", ""), "marble") : null,
		})),
	};
}
export const music = async () => (desktop() ? own(await invoke("music")) : null);
/** Answers null if no folder was picked. */
export const chooseMusic = async () => own(await invoke("choose_music"));
export const forgetMusic = () => invoke<void>("forget_music");
/** An address the player can use for one of your own songs. Release it when the song is over. */
export const songAddress = async (uri: string) =>
	URL.createObjectURL(new Blob([await invoke<ArrayBuffer>("music_song", { uri })], { type: songType(uri) }));
export const openEpisode = (uri: string) => invoke<void>("open_episode", { uri });

export const recentlyPlayed = () => invoke<Track[]>("recently_played");

export const artist = (uri: string) => invoke<ArtistDetail>("artist", { uri });

export const album = (uri: string) => invoke<AlbumDetail>("album", { uri });

export const dailyMixes = () => invoke<Playlist[]>("daily_mixes");

export const radio = (uri: string) => invoke<{ playlist: Playlist; tracks: Track[] }>("radio", { uri });
export const credits = (uri: string) => invoke<Credits>("credits", { uri });
export const following = (uri: string) => invoke<boolean>("following", { uri });
export const setFollowing = (uri: string, following: boolean) => invoke<void>("set_following", { uri, following });
export const coverVideo = (uri: string) => invoke<string | null>("cover_video", { uri });
export const previews = () => invoke<Preview[]>("previews");
export const genres = () => invoke<Genre[]>("genres");
export const devices = (playing: boolean, localOnly = true) =>
	invoke<{ devices: Device[]; retrySeconds: number | null } | null>("devices", { playing, localOnly });
export const playOn = (id: string, uris: string[], positionMs: number) =>
	invoke<{ uri: string; positionMs: number } | null>("play_on", { id, uris, positionMs });
export const genre = (uri: string) => invoke<GenrePage>("genre", { uri });

export function toAppError(e: unknown): AppError {
	if (typeof e === "object" && e !== null && "kind" in e && "message" in e) return e as AppError;
	return { kind: "other", message: e instanceof Error ? e.message : String(e) };
}

export function errorText(e: unknown): string {
	const { kind, message } = toAppError(e);
	if (kind === "playback_limited") {
		const { seconds, estimated } = message;
		const retry = new Date(Date.now() + seconds * 1000);
		if (estimated) {
			const time = retry.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
			return `Spotify refused to unlock this song (429) and didn’t say how long to wait. Trying again too soon doesn’t work, so Marble is waiting until ${time}. Press Play to start the song then.`;
		}
		const when = seconds >= 86400 ? retry.toLocaleString() : retry.toLocaleTimeString();
		return `Spotify asked Marble to wait until ${when} before starting another song (429).`;
	}
	return kind === "not_implemented" ? `${message} isn't written yet` : message;
}

export const desktop = () => typeof window !== "undefined" && isTauri();
export const mac = typeof navigator !== "undefined" && navigator.userAgent.includes("Mac");
export const loginStart = () => invoke<boolean>("login_start");
export const othersPlaying = () => invoke<number[]>("others_playing");
/** Whether any of this window can be seen. Only Windows needs asking. */
export const windowShown = () => (desktop() && !mac ? invoke<boolean>("window_shown") : Promise.resolve(true));
export const keepAwake = (on: boolean) => (desktop() ? invoke<void>("keep_awake", { on }) : Promise.resolve());
/** Opens or closes the lyrics window. With a second display, it fills that one. */
export const lyricsScreen = (on: boolean) => invoke<void>("lyrics_screen", { on });
export const menuBar = (on: boolean, song: string | null, playing: boolean) => invoke<void>("menu_bar", { on, song, playing });
/** Sets the shortcuts that work in every app. Returns the actions whose keys something else already uses. */
export const setShortcuts = (keys: Record<string, string>) => invoke<string[]>("set_shortcuts", { keys });
export const startupEnabled = () => invoke<boolean>("plugin:autostart|is_enabled");
export const changeStartup = (enable: boolean) =>
	invoke<void>(enable ? "plugin:autostart|enable" : "plugin:autostart|disable");

export const openSpotifySettings = () => invoke<void>("open_spotify_settings");
export type ProxyConfig = { kind: "System" | "No proxy" | "HTTP" | "SOCKS4" | "SOCKS5"; address: string };
export const proxySettings = (config?: ProxyConfig) => invoke<ProxyConfig>("proxy_settings", { config });

export const checkUpdate = () => invoke<{ version: string; notes: string } | null>("check_update");
export const installUpdate = () => invoke<void>("install_update");
export const restartApp = () => invoke<void>("restart_app");
