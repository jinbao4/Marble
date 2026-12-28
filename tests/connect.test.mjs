import { describe, expect, test } from "bun:test";
import { ConnectReporter } from "../src/lib/connect";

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
		expect(sent[0].slice(1)).toEqual([true, null]);
		reporter.update(true, sample);
		reporter.update(true, { ...sample, positionMs: 1500 });
		expect(sent).toHaveLength(2);
		reporter.update(true, { ...sample, seek: 1, positionMs: 50000 });
		reporter.update(true, { ...sample, seek: 1, positionMs: 50050, playing: false });
		reporter.update(true, null);
		expect(sent.map(s => s[2]?.positionMs ?? null)).toEqual([null, 1000, 50000, 50050, null]);
	});
	test("private session or opt-out clears without leaking a track; local files send no metadata", () => {
		const { reporter, sent } = setup();
		reporter.update(true, sample);
		reporter.update(false, { ...sample, source: 2 });
		reporter.update(false, sample);
		reporter.update(true, { ...sample, uri: "file:///private.mp3" });
		reporter.update(true, { ...sample, uri: "spotify:episode:1234567890123456789012" });
		expect(sent.map(s => s.slice(1))).toEqual([[true, sample], [false, null], [true, null]]);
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
