import { beforeEach, expect, test } from "bun:test";
import { playlistPlays } from "../src/lib/playlistPlays.ts";

const DAY = 24 * 60 * 60 * 1000;
const NOW = 1_800_000_000_000;
const uri = (id) => `spotify:playlist:${id}`;
const lists = ["a", "b", "c", "d"].map((id) => ({ uri: uri(id), name: id }));
const store = new Map();
const order = (now) => playlistPlays.ranking(now)(lists).map((p) => p.name).join("");

beforeEach(() => {
	store.clear();
	Object.defineProperty(globalThis, "localStorage", {
		configurable: true,
		value: {
			getItem: (key) => store.get(key) ?? null,
			setItem: (key, value) => void store.set(key, value),
			removeItem: (key) => void store.delete(key),
		},
	});
});

test("the most played playlists come first and the rest keep their order", () => {
	expect(order(NOW)).toBe("abcd");
	playlistPlays.add(uri("c"), NOW);
	playlistPlays.add(uri("d"), NOW);
	playlistPlays.add(uri("d"), NOW);
	expect(order(NOW)).toBe("dcab");
	expect(lists.map((p) => p.name).join("")).toBe("abcd");
});

test("an old favourite makes room for what's played now", () => {
	for (let i = 0; i < 10; i++) playlistPlays.add(uri("b"), NOW);
	for (let i = 0; i < 3; i++) playlistPlays.add(uri("c"), NOW + 60 * DAY);
	expect(order(NOW)).toBe("bcad");
	expect(order(NOW + 60 * DAY)).toBe("cbad");
});

test("starts from the playlists played last, and one real play beats that", () => {
	store.set("ssc:recent-entries", JSON.stringify([{ uri: uri("d") }, { uri: "spotify:track:x" }, { uri: uri("b") }]));
	expect(order(NOW)).toBe("dbac");
	playlistPlays.add(uri("a"), NOW);
	expect(order(NOW)).toBe("adbc");
});

test("songs, albums and broken storage are ignored", () => {
	playlistPlays.add("spotify:album:x", NOW);
	playlistPlays.add("", NOW);
	expect(store.size).toBe(0);
	store.set("ssc:playlist-plays", "{oops");
	expect(order(NOW)).toBe("abcd");
	store.set("ssc:playlist-plays", JSON.stringify({ [uri("b")]: { score: "9" }, [uri("c")]: null }));
	expect(order(NOW)).toBe("abcd");
});
