import { getLyrics } from "./api";
import { remember } from "./remember";
import type { Lyrics, Track } from "./types";

const recent = remember<Lyrics | null>(8);

export const loadLyrics = (track: Track) => recent(track.uri, () => getLyrics(track));

/** Gets lyrics ahead of time. They come from LRCLIB, so this never costs a Spotify unlock. */
export function warmLyrics(...tracks: (Track | undefined)[]) {
	for (const track of tracks) {
		if (track?.uri.startsWith("spotify:track:")) loadLyrics(track).catch(() => { /* Asked again when they're opened. */ });
	}
}
