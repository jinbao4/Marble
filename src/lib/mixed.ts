import type { Track } from "./types";

/** Every song once, in any order. */
export function mixed(lists: readonly Track[][], random = Math.random): Track[] {
	const tracks = [...new Map(lists.flat().map((track) => [track.uri, track])).values()];
	for (let i = tracks.length - 1; i > 0; i--) {
		const j = Math.floor(random() * (i + 1));
		[tracks[i], tracks[j]] = [tracks[j], tracks[i]];
	}
	return tracks;
}
