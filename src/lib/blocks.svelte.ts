import { preferences } from "./preferences.svelte";
import type { Link, Track } from "./types";

const KEY = "ssc:never-play";
const ALLOWED = "ssc:ai-allowed";
const LIST = "ssc:ai-artists";
const DAY_MS = 24 * 60 * 60 * 1000;
const ARTIST = "spotify:artist:";
// Kept up by volunteers, MIT licensed. The app's security policy allows this one address.
const SOURCE = "https://raw.githubusercontent.com/CennoxX/spotify-ai-blocker/main/SpotifyAiArtists.csv";

function read(key: string): unknown {
	try { return JSON.parse(localStorage.getItem(key) ?? "null"); } catch { return null; }
}
function write(key: string, value: unknown) {
	try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* This session only. */ }
}
const isLink = (value: Partial<Link> | null): value is Link => typeof value?.uri === "string" && typeof value.name === "string";

/** Artist ids from the list's `artist,id` rows. Names can hold commas, so the id is whatever comes last. */
export function artistIds(csv: string): string[] {
	return [...csv.matchAll(/,([a-zA-Z0-9]{22})\s*$/gm)].map(([, id]) => id);
}

/** Songs and artists that Marble passes over. Choosing one of their songs by hand still plays it. */
class Blocks {
	entries = $state<Link[]>([]);
	aiStatus = $state<"idle" | "loading" | "failed">("idle");
	#allowed = $state<string[]>([]);
	#ai = $state(new Set<string>());
	#aiAt = 0;

	constructor() {
		const entries = read(KEY);
		if (Array.isArray(entries)) this.entries = entries.filter(isLink);
		const allowed = read(ALLOWED);
		if (Array.isArray(allowed)) this.#allowed = allowed.filter((uri) => typeof uri === "string");
		const list = read(LIST) as { at?: unknown; ids?: unknown } | null;
		if (typeof list?.at === "number" && typeof list.ids === "string") {
			this.#ai = new Set(list.ids.match(/.{22}/g));
			this.#aiAt = list.at;
		}
	}

	get aiCount() { return this.#ai.size; }

	/** Whether an artist is on the AI list. */
	listed(uri: string) {
		return uri.startsWith(ARTIST) && this.#ai.has(uri.slice(ARTIST.length));
	}

	/** Whether the AI list is what blocks an artist. */
	ai(uri: string) {
		return preferences.values.skipAi && this.listed(uri);
	}

	/** Whether to put the AI tag on a song. */
	tagged(track: Pick<Track, "artists">) {
		return preferences.values.tagAi && !!track.artists?.some(({ uri }) => this.listed(uri));
	}

	/** Whether this one song or artist is blocked. */
	blocked(uri: string) {
		return this.entries.some((entry) => entry.uri === uri) || (this.ai(uri) && !this.#allowed.includes(uri));
	}

	/** Whether to pass over a song, because of itself or any of its artists. */
	has(track: Pick<Track, "uri" | "artists">) {
		return this.blocked(track.uri) || !!track.artists?.some(({ uri }) => this.blocked(uri));
	}

	set({ uri, name }: Link, blocked: boolean) {
		const rest = this.entries.filter((entry) => entry.uri !== uri);
		this.entries = blocked && !this.ai(uri) ? [{ uri, name }, ...rest] : rest;
		// Someone on the AI list stays allowed until they're blocked again.
		const allowed = this.#allowed.filter((other) => other !== uri);
		this.#allowed = !blocked && this.ai(uri) ? [uri, ...allowed] : allowed;
		write(KEY, this.entries);
		write(ALLOWED, this.#allowed);
	}

	/** Gets the AI list, at most once a day. An old copy stays in use if that fails. */
	async refreshAi(now = Date.now()) {
		if (this.aiStatus === "loading" || (this.#ai.size && now - this.#aiAt < DAY_MS)) return;
		this.aiStatus = "loading";
		try {
			const response = await fetch(SOURCE);
			const ids = response.ok ? artistIds(await response.text()) : [];
			if (!ids.length) throw new Error("No list");
			this.#ai = new Set(ids);
			this.#aiAt = now;
			write(LIST, { at: now, ids: ids.join("") });
			this.aiStatus = "idle";
		} catch {
			this.aiStatus = "failed";
		}
	}
}

export const blocks = new Blocks();
