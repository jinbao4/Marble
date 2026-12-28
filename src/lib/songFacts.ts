import type { Track } from "./types";

/** "12 songs" and "51 min", each kept on one line. */
export function songFacts(tracks: readonly Pick<Track, "durationMs">[]): string[] {
	const minutes = Math.max(1, Math.round(tracks.reduce((sum, track) => sum + track.durationMs, 0) / 60_000));
	const hours = Math.floor(minutes / 60);
	const length = hours ? `${hours} hr${minutes % 60 ? ` ${minutes % 60} min` : ""}` : `${minutes} min`;
	return [`${tracks.length.toLocaleString("en")} ${tracks.length === 1 ? "song" : "songs"}`, ...(tracks.length ? [length] : [])].map((fact) => fact.replaceAll(" ", "\u00a0"));
}
