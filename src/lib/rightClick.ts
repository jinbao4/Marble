import { spotifyLink } from "./spotifyLink";
import type { Track } from "./types";

export type Clicked = { track: Track; at?: number } | { uri: string | null; href?: string };

const songs = new WeakMap<Element, () => { track: Track; at?: number }>();

/** Attach to a song's row, so right-clicking anywhere on it opens the song's menu. */
export const songMenu = (get: () => { track: Track; at?: number }) => (row: Element) => {
	songs.set(row, get);
	return () => void songs.delete(row);
};

/** The playlist, album, artist or podcast a Marble address opens. */
export function placeIn(address: string, base: string): string | null {
	const url = new URL(address, base);
	if (url.origin !== new URL(base).origin || !/^\/(playlist|album|artist|podcast)$/.test(url.pathname)) return null;
	const uri = url.searchParams.get("uri");
	return uri && spotifyLink(uri) ? uri : null;
}

/** What was right-clicked. A song's row wins over the names inside it, then links, then the page itself. */
export function clicked(target: Element | null, page: string): Clicked | null {
	for (let node = target; node; node = node.parentElement) {
		const song = songs.get(node);
		if (song) return song();
	}
	const link = target?.closest("a[href]")?.getAttribute("href");
	if (link?.startsWith("/")) return { uri: placeIn(link, page), href: link };
	const uri = target?.closest("main") && placeIn(page, page);
	return uri ? { uri } : null;
}
