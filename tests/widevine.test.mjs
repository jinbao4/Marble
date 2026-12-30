import { expect, test } from "bun:test";
import { feed } from "../src/lib/widevine.ts";

// Four ten-second segments of 100 bytes, after 50 bytes that describe the audio.
const song = { urls: ["https://a.test/song", "https://b.test/song"], pssh: "", start: 50, timescale: 1000,
	segments: [[100, 10_000], [100, 10_000], [100, 10_000], [100, 10_000]] };

async function withSource(run) {
	const asked = [];
	let source;
	const state = { asked, answer: () => 206, source: () => source, revoked: 0 };
	class Buffer extends EventTarget {
		parts = [];
		updating = false;
		get buffered() {
			return { length: this.parts.length, start: (i) => this.parts[i][0], end: (i) => this.parts[i][1] };
		}
		appendBuffer(data) {
			const start = new Uint32Array(data)[0];
			if (start >= 50) this.parts.push([(start - 50) / 10, (start + 50) / 10]);
			setTimeout(() => this.dispatchEvent(new Event("updateend")));
		}
	}
	class Source extends EventTarget {
		constructor() { super(); source = this; }
		readyState = "open";
		addSourceBuffer(type) { this.type = type; return (this.buffer = new Buffer()); }
		endOfStream(problem) { this.readyState = "ended"; this.ended = problem ?? "done"; }
	}
	const before = { MediaSource: globalThis.MediaSource, fetch: globalThis.fetch, make: URL.createObjectURL, revoke: URL.revokeObjectURL };
	globalThis.MediaSource = Source;
	globalThis.fetch = async (url, { headers }) => {
		const range = headers.Range.replace("bytes=", "");
		asked.push(`${new URL(url).host} ${range}`);
		const status = state.answer(url, range);
		return { status, arrayBuffer: async () => new Uint32Array([Number(range.split("-")[0])]).buffer };
	};
	URL.createObjectURL = () => "blob:song";
	URL.revokeObjectURL = () => { state.revoked++; };
	const audio = Object.assign(new EventTarget(), { currentTime: 0, src: "" });
	state.open = async () => { source.dispatchEvent(new Event("sourceopen")); await Bun.sleep(30); };
	try { await run(audio, state); } finally {
		globalThis.MediaSource = before.MediaSource;
		globalThis.fetch = before.fetch;
		URL.createObjectURL = before.make;
		URL.revokeObjectURL = before.revoke;
	}
}

test("a song loads in order, once, and then ends", () => withSource(async (audio, state) => {
	feed(audio, song);
	expect(audio.src).toBe("blob:song");
	await state.open();
	expect(state.source().duration).toBe(40);
	expect(state.asked).toEqual(["a.test 0-49", "a.test 50-149", "a.test 150-249", "a.test 250-349", "a.test 350-449"]);
	expect(state.source().ended).toBe("done");
	expect(state.revoked).toBe(1);
	audio.dispatchEvent(new Event("timeupdate"));
	await Bun.sleep(5);
	expect(state.asked.length).toBe(5);
}));

test("a long song only loads a little ahead, and from wherever you skip to", () => withSource(async (audio, state) => {
	feed(audio, { ...song, segments: Array(60).fill([100, 10_000]) });
	await state.open();
	const first = state.asked.length;
	expect(first).toBeLessThan(16);
	expect(state.source().ended).toBeUndefined();
	audio.currentTime = 405;
	audio.dispatchEvent(new Event("seeking"));
	await Bun.sleep(30);
	expect(state.asked[first]).toBe("a.test 4050-4149");
}));

test("another address is tried before giving up", () => withSource(async (audio, state) => {
	state.answer = (url) => url.includes("a.test") ? 403 : 206;
	feed(audio, song);
	await state.open();
	expect(state.source().ended).toBe("done");
	expect(state.asked.slice(0, 2)).toEqual(["a.test 0-49", "b.test 0-49"]);
}));

test("audio that can't load shows as an error", () => withSource(async (audio, state) => {
	state.answer = () => 403;
	feed(audio, song);
	await state.open();
	expect(state.source().ended).toBe("network");
}));

test("nothing more loads once the player moves on", () => withSource(async (audio, state) => {
	feed(audio, song);
	state.answer = (url, range) => {
		if (range.startsWith("50-")) state.source().dispatchEvent(new Event("sourceclose"));
		return 206;
	};
	await state.open();
	audio.dispatchEvent(new Event("timeupdate"));
	await Bun.sleep(5);
	expect(state.asked).toEqual(["a.test 0-49", "a.test 50-149"]);
	expect(state.source().ended).toBeUndefined();
}));

test("a song rides out a dropped connection", () => withSource(async (audio, state) => {
	const online = globalThis.fetch;
	let drops = 2;
	globalThis.fetch = async (url, options) => {
		if (options.headers.Range === "bytes=150-249" && drops-- > 0) throw new TypeError("Failed to fetch");
		return online(url, options);
	};
	feed(audio, song);
	await state.open();
	expect(state.source().ended).toBeUndefined();
	await Bun.sleep(1100);
	expect(state.source().ended).toBe("done");
	expect(state.source().buffer.parts.length).toBe(4);
}));

test("a song without internet waits while there's something to play or it's paused, then gives up", () => withSource(async (audio, state) => {
	const { setTimeout } = globalThis;
	const waits = [];
	globalThis.setTimeout = (done, ms, ...args) => {
		if (ms >= 1000) waits.push(ms);
		return setTimeout(done, ms >= 1000 ? 0 : ms, ...args);
	};
	const online = globalThis.fetch;
	globalThis.fetch = async (url, options) => {
		if (options.headers.Range !== "bytes=0-49" && options.headers.Range !== "bytes=50-149") throw new TypeError("Failed to fetch");
		return online(url, options);
	};
	try {
		feed(audio, song);
		await state.open();
		await Bun.sleep(50);
		// Ten seconds are loaded, so there's no hurry.
		expect(waits.slice(0, 5)).toEqual([1000, 2000, 4000, 8000, 8000]);
		expect(state.source().ended).toBeUndefined();
		audio.currentTime = 12;
		audio.paused = true;
		await Bun.sleep(50);
		expect(state.source().ended).toBeUndefined();
		waits.length = 0;
		audio.paused = false;
		await Bun.sleep(80);
		expect(state.source().ended).toBe("network");
		expect(waits.length).toBeLessThan(10);
	} finally { globalThis.setTimeout = setTimeout; globalThis.fetch = online; }
}));
