import { describe, expect, test } from "bun:test";
import { ConnectReporter } from "../src/lib/connect";
import { selection } from "../src/lib/connectCommands";

const sample = {
	uri: "spotify:track:1234567890123456789012", source: 1, seek: 0,
	positionMs: 1000, durationMs: 180000, timestampMs: 10000, playing: true
};
const setup = () => {
	const sent = [];
	const reporter = new ConnectReporter(async (...args) => { sent.push(args); });
	return { reporter, sent };
};
describe("Spotify Connect reporting", () => {
	test("off by default, no parked songs or progress ticks; a real seek and pause are sent", () => {
		const { reporter, sent } = setup();
		reporter.update(false, sample);
		expect(sent).toEqual([]);
		reporter.update(true, { ...sample, playing: false });
		expect(sent[0].slice(1)).toEqual([true, false, null]);
		reporter.update(true, sample);
		reporter.update(true, { ...sample, positionMs: 1500 });
		expect(sent).toHaveLength(2);
		reporter.update(true, { ...sample, seek: 1, positionMs: 50000 });
		reporter.update(true, { ...sample, seek: 1, positionMs: 50050, playing: false });
		reporter.update(true, null);
		expect(sent.map(s => s[3]?.positionMs ?? null)).toEqual([null, 1000, 50000, 50050, null]);
	});
	test("private session or opt-out clears without leaking a track; local files send no metadata", () => {
		const { reporter, sent } = setup();
		reporter.update(true, sample);
		reporter.update(false, { ...sample, source: 2 });
		reporter.update(false, sample);
		reporter.update(true, { ...sample, uri: "file:///private.mp3" });
		reporter.update(true, { ...sample, uri: "spotify:episode:1234567890123456789012" });
		expect(sent.map(s => s.slice(1))).toEqual([[true, false, sample], [false, false, null], [true, false, null]]);
		expect(sent[1][0]).toBeGreaterThan(sent[0][0]);
	});
	test("network failure does not retry and does not prevent subsequent real changes", async () => {
		let calls = 0;
		const reporter = new ConnectReporter(async () => { calls++; throw Error("offline"); });
		reporter.update(true, sample);
		reporter.update(true, { ...sample, positionMs: 1001 });
		await Promise.resolve();
		expect(calls).toBe(1);
		reporter.update(true, { ...sample, playing: false });
		expect(calls).toBe(2);
	});
});

describe("songs picked in another Spotify app", () => {
	const id = (n) => `spotify:track:${String(n).padStart(22, "0")}`;
	const track = (n) => ({ uri: id(n), title: `Song ${n}` });
	const play = (extra) => ({ context: null, tracks: [], uri: null, index: null, queued: [], positionMs: 0, paused: false, shuffle: null, repeat: null, ...extra });
	const looked = [];
	const from = {
		playlist: async (uri) => ({ playlist: { uri, name: "Mix" }, tracks: [track(1), track(2), track(1)] }),
		album: async () => { throw Error("offline"); },
		artist: async () => ({ popular: [track(5)] }),
		songs: async (uris) => { looked.push(uris); return uris.map((uri) => track(Number(uri.slice(14)))); },
	};
	test("uses the row that was pressed, even when a playlist has the song twice", async () => {
		const context = "spotify:playlist:abc";
		expect(await selection(play({ context, uri: id(1), index: 2 }), from)).toMatchObject({ uri: context, index: 2 });
		expect(await selection(play({ context, uri: id(1), index: 1 }), from)).toMatchObject({ index: 0 });
		expect(await selection(play({ context }), from)).toMatchObject({ index: 0 });
		expect((await selection(play({ context: "spotify:user:me:collection" }), from)).uri).toBe("spotify:collection:tracks");
		expect(looked).toEqual([]);
	});
	test("looks up songs from places Marble can't open, or a list that won't load", async () => {
		const tracks = [id(1), id(2), id(3)];
		for (const context of ["spotify:search:love", "spotify:album:abc"]) {
			const picked = await selection(play({ context, tracks, uri: id(2) }), from);
			expect(picked.tracks.map((t) => t.uri)).toEqual([id(2), id(3)]);
			expect(picked).toMatchObject({ uri: "", index: 0 });
		}
		expect((await selection(play({ context: "spotify:playlist:abc", uri: id(9) }), from)).tracks[0].uri).toBe(id(9));
		expect((await selection(play({ context: id(7) }), from)).tracks).toHaveLength(1);
		expect(await selection(play({ context: "spotify:station:x" }), from)).toBeNull();
		await expect(selection(play({ context: "spotify:album:abc" }), from)).rejects.toThrow("offline");
	});
	test("tries again after losing the connection, slower each time, and stops when turned off", async () => {
		const original = { set: globalThis.setTimeout, clear: globalThis.clearTimeout };
		const waits = [];
		let run;
		globalThis.setTimeout = (done, ms) => { waits.push(ms / 1000); run = done; return waits.length; };
		globalThis.clearTimeout = () => { run = undefined; };
		try {
			const sent = [];
			let connected = false;
			const reporter = new ConnectReporter(async (...args) => { sent.push(args); return connected; });
			const settle = async () => { for (let i = 0; i < 4; i++) await Promise.resolve(); };
			reporter.update(true, sample);
			await settle();
			for (let i = 0; i < 4; i++) { run(); await settle(); }
			expect(waits).toEqual([5, 15, 60, 300, 300]);
			connected = true;
			run();
			await settle();
			expect(waits).toHaveLength(5);
			expect(sent.at(-1).slice(1, 3)).toEqual([true, true]);
			expect(sent.at(-1)[3].uri).toBe(sample.uri);
			reporter.lost();
			reporter.lost();
			expect(waits).toHaveLength(6);
			reporter.update(false, null);
			expect(run).toBeUndefined();
			reporter.lost();
			expect(waits).toHaveLength(6);
		} finally {
			globalThis.setTimeout = original.set;
			globalThis.clearTimeout = original.clear;
		}
	});
});
