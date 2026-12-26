import { LIKED_URI } from "./collection";
import type { Playlist } from "./types";

// How much each playlist gets played, so Home can put the favourites first.
// Kept on this device, and only while saving history is on.
const KEY = "ssc:playlist-plays";
const RECENT = "ssc:recent-entries";
const MAX = 200;
// A play counts half as much after two weeks, so old favourites make room for new ones.
const HALF_LIFE_MS = 14 * 24 * 60 * 60 * 1000;

type Plays = Record<string, { score: number; at: number }>;

const counts = (uri: unknown): uri is string =>
	typeof uri === "string" && (uri === LIKED_URI || /^spotify:playlist:[a-zA-Z0-9]{1,128}$/.test(uri));

function read(key: string) {
	try { return JSON.parse(localStorage.getItem(key) ?? "null"); } catch { return null; }
}

function load(now: number): Plays {
	const saved = read(KEY);
	const plays: Plays = {};
	if (saved && typeof saved === "object") {
		for (const [uri, play] of Object.entries<Plays[string]>(saved)) {
			if (counts(uri) && play?.score > 0 && Number.isFinite(play.score) && Number.isFinite(play.at)) plays[uri] = play;
		}
		return plays;
	}
	// Nothing counted yet. Start from the playlists played last, each worth less than one song.
	const recent = read(RECENT);
	const uris = Array.isArray(recent) ? recent.map((entry) => entry?.uri).filter(counts) : [];
	uris.forEach((uri, i) => (plays[uri] = { score: (uris.length - i) / (uris.length + 1), at: now }));
	return plays;
}

const score = (play: Plays[string] | undefined, now: number) =>
	play ? play.score * 0.5 ** (Math.max(0, now - play.at) / HALF_LIFE_MS) : 0;

export const playlistPlays = {
	/** Counts one song listened to from a playlist. Anything else is ignored. */
	add(uri: string, now = Date.now()) {
		if (!counts(uri)) return;
		const plays = load(now);
		plays[uri] = { score: score(plays[uri], now) + 1, at: now };
		const kept = Object.entries(plays).sort(([, a], [, b]) => score(b, now) - score(a, now)).slice(0, MAX);
		try { localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(kept))); } catch { /* Losing a count is harmless. */ }
	},
	/** Sorts by most played as of now. Playlists that never get played keep their order at the end. */
	ranking(now = Date.now()) {
		const plays = load(now);
		return (playlists: Playlist[]) => playlists.toSorted((a, b) => score(plays[b.uri], now) - score(plays[a.uri], now));
	},
};
