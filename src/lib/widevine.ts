import { mac } from "./api";
import type { Segments } from "./types";

// Plays Spotify's protected songs where Apple's copy protection doesn't exist. The
// browser's own Widevine module unlocks and decodes them. Marble only passes messages along.
const SYSTEM = "com.widevine.alpha";
const TYPE = 'audio/mp4; codecs="mp4a.40.2"';
const AHEAD_S = 120;

export const hasWidevine = () => typeof MediaSource !== "undefined" && typeof navigator !== "undefined"
	&& "requestMediaKeySystemAccess" in navigator;

/** Whether the equalizer reaches Spotify songs. Apple's protected player never lets go of its sound. */
export const shapesStreams = () => !mac && hasWidevine();

let access: Promise<MediaKeySystemAccess> | undefined;

function widevine() {
	if (!access) {
		const request = navigator.requestMediaKeySystemAccess(SYSTEM, [{
			initDataTypes: ["cenc"],
			audioCapabilities: [{ contentType: TYPE, robustness: "SW_SECURE_CRYPTO" }],
		}]);
		access = request;
		// Windows can still be fetching Widevine on the first run, so ask again next time.
		request.catch(() => { if (access === request) access = undefined; });
	}
	return access.catch(() => {
		throw new Error("Widevine isn’t ready on this PC. Wait a minute, then press Play again.");
	});
}

/** Gets an audio element ready for protected songs. Each element keeps its own keys. */
export async function widevineKeys(audio: HTMLAudioElement, certificate: () => Promise<number[]>) {
	if (audio.mediaKeys) return audio.mediaKeys;
	const system = await widevine();
	const keys = await system.createMediaKeys();
	await keys.setServerCertificate(new Uint8Array(await certificate()));
	await audio.setMediaKeys(keys);
	return keys;
}

async function read(urls: string[], start: number, end: number, signal: AbortSignal) {
	let problem: unknown;
	for (const url of urls) {
		try {
			const response = await fetch(url, { headers: { Range: `bytes=${start}-${end}` }, signal });
			if (response.status === 206) return await response.arrayBuffer();
			problem = new Error(`The audio server returned ${response.status}.`);
		} catch (error) {
			if (signal.aborted) throw error;
			problem = error;
		}
	}
	throw problem;
}

/**
 * Loads a song piece by piece, a little ahead of what's playing. It stops by itself
 * when the element moves on to something else, and shows trouble as the element's error.
 */
export function feed(audio: HTMLAudioElement, { urls, start, timescale, segments }: Segments) {
	let bytes = start;
	let time = 0;
	const parts = segments.map(([size, duration]) => {
		const part = { start: bytes, end: bytes + size - 1, from: time / timescale, to: (time + duration) / timescale };
		bytes += size;
		time += duration;
		return part;
	});
	const source = new MediaSource();
	const stop = new AbortController();
	const { signal } = stop;
	let buffer: SourceBuffer;
	let busy = false;
	let last = -1;

	const append = (data: ArrayBuffer) => new Promise<void>((done, failed) => {
		buffer.addEventListener("updateend", () => done(), { once: true });
		buffer.addEventListener("error", () => failed(new Error("The audio couldn’t be read.")), { once: true });
		buffer.appendBuffer(data);
	});
	const loaded = (seconds: number) => {
		for (let i = 0; i < buffer.buffered.length; i++) {
			if (buffer.buffered.start(i) <= seconds && seconds < buffer.buffered.end(i)) return true;
		}
		return false;
	};
	const wanted = () => parts.findIndex(({ from, to }) =>
		to > audio.currentTime && from <= audio.currentTime + AHEAD_S && !loaded((from + to) / 2));

	async function fill() {
		if (busy || signal.aborted) return;
		busy = true;
		try {
			for (let next = wanted(); next >= 0; next = wanted()) {
				// Asking for the same piece forever would never play anything.
				if (next === last) throw new Error("The audio didn’t match its index.");
				const data = await read(urls, parts[next].start, parts[next].end, signal);
				if (signal.aborted) return;
				await append(data);
				last = next;
			}
			if (source.readyState === "open" && parts[parts.length - 1].from <= audio.currentTime + AHEAD_S) source.endOfStream();
		} catch {
			if (!signal.aborted && source.readyState === "open" && !buffer.updating) source.endOfStream("network");
		} finally {
			busy = false;
		}
	}

	source.addEventListener("sourceopen", async () => {
		URL.revokeObjectURL(address);
		try {
			source.duration = time / timescale;
			buffer = source.addSourceBuffer(TYPE);
			const init = await read(urls, 0, start - 1, signal);
			if (signal.aborted) return;
			await append(init);
		} catch {
			if (!signal.aborted && source.readyState === "open") source.endOfStream("network");
			return;
		}
		for (const event of ["timeupdate", "seeking", "waiting"]) audio.addEventListener(event, fill, { signal });
		void fill();
	}, { once: true });
	source.addEventListener("sourceclose", () => stop.abort(), { once: true });
	const address = URL.createObjectURL(source);
	audio.src = address;
}
