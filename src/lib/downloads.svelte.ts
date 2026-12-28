import { downloadEpisode, downloads as savedDownloads, removeDownload } from "./api";
import type { Saved, Track } from "./types";

/** Podcast episodes kept on this computer. */
class Downloads {
	saved = $state.raw<Saved[]>([]);
	/** How far each one is, from 0 to 1. */
	going = $state.raw<Record<string, number>>({});
	#loaded = false;

	async load() {
		if (this.#loaded) return;
		this.#loaded = true;
		try {
			const found = await savedDownloads();
			// One that finished meanwhile is already here.
			const here = new Set(this.saved.map(({ uri }) => uri));
			this.saved = [...this.saved, ...found.filter(({ uri }) => !here.has(uri))];
		} catch {
			this.#loaded = false;
		}
	}

	has(uri: string) { return this.saved.some((episode) => episode.uri === uri); }

	#progress(uri: string, done?: number) {
		const { [uri]: _, ...rest } = this.going;
		this.going = done === undefined ? rest : { ...rest, [uri]: done };
	}

	/** Answers whether it's here now. Stopping it isn't an error. */
	async start({ uri, title, artist, album, durationMs, artwork }: Track): Promise<boolean> {
		if (this.has(uri)) return true;
		if (uri in this.going) return false;
		this.#progress(uri, 0);
		try {
			const saved = await downloadEpisode({ uri, title, artist, album, durationMs, artwork }, (done) => {
				if (uri in this.going) this.#progress(uri, done);
			});
			if (saved && !this.has(uri)) this.saved = [saved, ...this.saved];
			return !!saved;
		} finally {
			this.#progress(uri);
		}
	}

	async remove(uri: string) {
		await removeDownload(uri);
		this.saved = this.saved.filter((episode) => episode.uri !== uri);
	}
}

export const downloads = new Downloads();

/** 48 MB */
export function size(bytes: number) {
	return bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`;
}
