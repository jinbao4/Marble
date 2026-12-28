import { afterAll, beforeEach, expect, test } from "bun:test";
import { allPlaces, keepPlace, placeOf } from "../src/lib/episodePlaces.ts";

const saved = new Map();
beforeEach(() => {
	saved.clear();
	globalThis.localStorage = { getItem: (key) => saved.get(key) ?? null, setItem: (key, value) => saved.set(key, value) };
});
afterAll(() => { delete globalThis.localStorage; });
const episode = { uri: "e", durationMs: 3_600_000, playedMs: 60_000, finished: false };

test("an episode carries on where it was left, here before Spotify", () => {
	expect(placeOf(episode)).toEqual({ ms: 60_000, done: false });
	keepPlace("e", 90_000.4, episode.durationMs);
	expect(placeOf(episode)).toEqual({ ms: 90_000, done: false });
});

test("a finished episode starts over", () => {
	keepPlace("e", 3_590_000, episode.durationMs);
	expect(placeOf(episode)).toEqual({ ms: 0, done: true });
	expect(placeOf({ ...episode, uri: "x", finished: true })).toEqual({ ms: 0, done: true });
});

test("only the latest places are kept, and broken storage is no problem", () => {
	for (let i = 0; i < 305; i++) keepPlace(`e${i}`, 1000, 0);
	expect(allPlaces().size).toBe(300);
	expect(allPlaces().has("e4")).toBe(false);
	saved.set("marble:episode-places", "{");
	expect(placeOf(episode).ms).toBe(60_000);
});
