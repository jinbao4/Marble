import { spotifyLink } from "./spotifyLink";
import type { Track } from "./types";

export type Clicked = { track: Track; at?: number } | { uri: string | null; href?: string } | { folder: string };
/** Set too when it was one of the recently played things. */
export type Recent = { recent?: string };

const songs = new WeakMap<Element, () => { track: Track; at?: number }>();

export const songMenu = (get: () => { track: Track; at?: number }) => (row: Element) => {
	songs.set(row, get);
	return () => void songs.delete(row);
};

export function placeIn(address: string, base: string): string | null {
	const url = new URL(address, base);
	if (url.origin !== new URL(base).origin || !/^\/(playlist|album|artist|podcast)$/.test(url.pathname)) return null;
	const uri = url.searchParams.get("uri");
	return uri && spotifyLink(uri) ? uri : null;
}

/** What was right-clicked. A song's row wins over the names inside it, then links, then the page itself. */
export function clicked(target: Element | null, page: string): (Clicked & Recent) | null {
	const recent = target?.closest("[data-recent]")?.getAttribute("data-recent") ?? undefined;
	const what = thing(target, page);
	return what && recent ? { ...what, recent } : what;
}

function thing(target: Element | null, page: string): Clicked | null {
	const folder = target?.closest("[data-folder]")?.getAttribute("data-folder");
	if (folder) return { folder };
	for (let node = target; node; node = node.parentElement) {
		const song = songs.get(node);
		if (song) return song();
	}
	const link = target?.closest("a[href]")?.getAttribute("href");
	if (link?.startsWith("/")) return { uri: placeIn(link, page), href: link };
	const uri = target?.closest("main") && placeIn(page, page);
	return uri ? { uri } : null;
}
