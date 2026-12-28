import type { Track } from "./types";

/** Songs from your music folder, which Rust reads. The other kind of own file only lasts until Marble closes. */
export const inFolder = (uri?: string) => !!uri?.startsWith("marble:song:");
export const isLocal = (uri?: string) => !!uri?.startsWith("blob:") || inFolder(uri);

const types: Record<string, string> = {
	mp3: "audio/mpeg", m4a: "audio/mp4", aac: "audio/aac", flac: "audio/flac", wav: "audio/wav",
	aif: "audio/aiff", aiff: "audio/aiff", ogg: "audio/ogg", opus: "audio/ogg",
};
/** The kind of audio, from the end of a song's name. */
export const songType = (uri: string) => types[uri.slice(uri.lastIndexOf(".") + 1)] ?? "";

class LocalFiles {
	tracks = $state<Track[]>([]);
	#added = new Set<string>();

	add(files: FileList) {
		for (const file of files) {
			const key = JSON.stringify([file.name, file.size, file.lastModified]);
			if (this.#added.has(key)) continue;
			this.#added.add(key);
			this.tracks.push({
				uri: URL.createObjectURL(file),
				title: file.name.replace(/\.[^.]+$/, ""),
				artist: "Local file", album: "", durationMs: 0, artwork: null,
			});
		}
	}
}
export const localFiles = new LocalFiles();
