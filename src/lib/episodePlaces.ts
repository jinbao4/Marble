import type { Episode } from "./types";

const KEY = "marble:episode-places";
const MOST = 300;
/** This close to the end counts as heard, since many episodes finish with credits. */
const END_MS = 30_000;

type Place = { ms: number; done: boolean };

function read(): Map<string, Place> {
	try {
		const saved = JSON.parse(localStorage.getItem(KEY) ?? "[]");
		return new Map(Array.isArray(saved) ? saved.filter((row) => typeof row?.[0] === "string" && typeof row[1]?.ms === "number") : []);
	} catch {
		return new Map();
	}
}

/** Remembers how far you got in an episode. */
export function keepPlace(uri: string, ms: number, durationMs: number) {
	const places = read();
	const done = durationMs > 0 && ms >= durationMs - END_MS;
	places.delete(uri);
	places.set(uri, { ms: done ? 0 : Math.round(ms), done });
	try { localStorage.setItem(KEY, JSON.stringify([...places].slice(-MOST))); } catch { /* It starts over next time. */ }
}

/** Where to carry on. What was heard here counts first, then what Spotify knows. */
export function placeOf(episode: Pick<Episode, "uri" | "durationMs" | "playedMs" | "finished">, places = read()): Place {
	const here = places.get(episode.uri);
	if (here) return here;
	const ms = episode.playedMs ?? 0;
	const done = !!episode.finished || (episode.durationMs > 0 && ms >= episode.durationMs - END_MS);
	return { ms: done ? 0 : ms, done };
}

export const allPlaces = read;
