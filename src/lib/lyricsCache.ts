import { getLyrics } from "./api";
import type { Lyrics, Track } from "./types";

const KEEP = 8;
const found = new Map<string, Promise<Lyrics | null>>();

/** Lyrics for a song. Everything that shows them shares one request, and the last few are kept. */
export function loadLyrics(track: Track): Promise<Lyrics | null> {
	const known = found.get(track.uri);
	if (known) return known;
	const request = getLyrics(track);
	found.set(track.uri, request);
	if (found.size > KEEP) found.delete(found.keys().next().value!);
	request.catch(() => {
		if (found.get(track.uri) === request) found.delete(track.uri);
	});
	return request;
}

/** Gets lyrics ahead of time. They come from LRCLIB, so this never costs a Spotify unlock. */
export function warmLyrics(...tracks: (Track | undefined)[]) {
	for (const track of tracks) {
		if (track?.uri.startsWith("spotify:track:")) loadLyrics(track).catch(() => { /* Asked again when they're opened. */ });
	}
}
