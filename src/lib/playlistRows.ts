import type { Playlist, Track } from "./types";

export function moved<T>(items: readonly T[], from: number, to: number): T[] {
	const next = [...items];
	next.splice(to, 0, ...next.splice(from, 1));
	return next;
}

/** The songs that aren't in the playlist yet. */
export const missingFrom = (known: Track[] | undefined, tracks: Track[]) => {
	const there = new Set(known?.map((track) => track.uri));
	return tracks.filter((track) => !there.has(track.uri));
};

/** Playlists you can change, with the ones used last on top. */
export function choices(library: Playlist[], used: readonly string[]): Playlist[] {
	const rank = (playlist: Playlist) => { const at = used.indexOf(playlist.uri); return at < 0 ? used.length : at; };
	return library.filter((playlist) => playlist.editable).sort((a, b) => rank(a) - rank(b));
}
