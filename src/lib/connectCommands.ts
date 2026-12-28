import type { AlbumDetail, ArtistDetail, Playlist, Track } from "./types";
import { LIKED_URI } from "./collection";

/** What another Spotify app on this account asked for. */
export type ConnectPlay = {
	context: string | null;
	tracks: string[];
	uri: string | null;
	index: number | null;
	queued: string[];
	positionMs: number;
	paused: boolean;
	shuffle: boolean | null;
	repeat: boolean | null;
};
export type ConnectCommand =
	| ({ action: "play" } & ConnectPlay)
	| { action: "here" } | { action: "pause" } | { action: "resume" } | { action: "previous" }
	| { action: "next"; uri: string | null }
	| { action: "seek"; positionMs: number }
	| { action: "shuffle"; on: boolean } | { action: "repeat"; on: boolean }
	| { action: "queue"; uri: string };

export type Lookups = {
	playlist: (uri: string) => Promise<{ playlist: Playlist; tracks: Track[] }>;
	album: (uri: string) => Promise<Pick<AlbumDetail, "tracks">>;
	artist: (uri: string) => Promise<Pick<ArtistDetail, "popular">>;
	songs: (uris: string[]) => Promise<Track[]>;
};
export type Selection = { uri: string; tracks: Track[]; index: number; playlist: Playlist | null };

const MOST_LOOKUPS = 50;

async function open(uri: string | null, from: Lookups): Promise<Omit<Selection, "index"> | null> {
	if (!uri) return null;
	if (/^spotify:(user:[^:]+:)?collection(:tracks)?$/.test(uri)) uri = LIKED_URI;
	if (uri === LIKED_URI || /^spotify:playlist:[a-zA-Z0-9]+$/.test(uri)) return { uri, ...(await from.playlist(uri)) };
	if (/^spotify:album:[a-zA-Z0-9]+$/.test(uri)) return { uri, tracks: (await from.album(uri)).tracks, playlist: null };
	if (/^spotify:artist:[a-zA-Z0-9]+$/.test(uri)) return { uri, tracks: (await from.artist(uri)).popular, playlist: null };
	return null;
}

/** Finds the songs to play. A song that its list doesn't have here still plays, with the list after it. */
export async function selection(play: ConnectPlay, from: Lookups): Promise<Selection | null> {
	const row = play.index === null ? undefined : play.tracks[play.index];
	const single = play.context?.startsWith("spotify:track:") ? play.context : null;
	const wanted = play.uri ?? row ?? single;
	const list = await open(play.context, from).catch((error) => {
		// The song can still play without the rest of its list.
		if (wanted || play.tracks.length) return null;
		throw error;
	});
	if (list?.tracks.length) {
		if (!wanted) {
			const last = list.tracks.length - 1;
			return { ...list, index: play.shuffle ? Math.floor(Math.random() * list.tracks.length) : Math.min(play.index ?? 0, last) };
		}
		// A playlist can have the same song twice, so the row that was pressed comes first.
		const index = play.index !== null && list.tracks[play.index]?.uri === wanted
			? play.index
			: list.tracks.findIndex((track) => track.uri === wanted);
		if (index >= 0) return { ...list, index };
		const [song] = await from.songs([wanted]);
		return song ? { ...list, tracks: [song, ...list.tracks], index: 0, uri: "", playlist: null } : null;
	}
	const at = wanted ? play.tracks.indexOf(wanted) : 0;
	const uris = at >= 0 && play.tracks.length ? play.tracks.slice(at, at + MOST_LOOKUPS) : wanted ? [wanted] : [];
	if (!uris.length) return null;
	const tracks = await from.songs([...new Set(uris)]);
	return tracks.length && (!wanted || tracks[0].uri === wanted) ? { uri: "", tracks, index: 0, playlist: null } : null;
}
