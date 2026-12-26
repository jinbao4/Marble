import { expect, test } from "bun:test";
import { savedSort, saveSort, sortTracks } from "../src/lib/sort.ts";

const songs = [
	{ uri: "a", title: "élan", artist: "Zed", album: "Part 10", durationMs: 3 },
	{ uri: "b", title: "Zoo", artist: "abba", album: "Part 2", durationMs: 1 },
	{ uri: "c", title: "Apple", artist: "Abba", album: "Part 2", durationMs: 2 },
];
const order = (by, reversed = false) => sortTracks(songs, { by, reversed }).map(({ uri }) => uri).join("");

test("sorts by each column, both ways, without changing the playlist", () => {
	expect(order("Title")).toBe("cab");
	expect(order("Title", true)).toBe("bac");
	expect(order("Artist")).toBe("bca");
	expect(order("Album")).toBe("bca");
	expect(order("Length")).toBe("bca");
	expect(order("Playlist order")).toBe("abc");
	expect(order("Playlist order", true)).toBe("cba");
	expect(songs.map(({ uri }) => uri).join("")).toBe("abc");
});

test("remembers each playlist's order and forgets the usual one", () => {
	const before = globalThis.localStorage;
	const saved = new Map();
	globalThis.localStorage = { getItem: (key) => saved.get(key) ?? null, setItem: (key, value) => void saved.set(key, value) };
	try {
		saveSort("one", { by: "Artist", reversed: true });
		saveSort("two", { by: "Title", reversed: false });
		expect(savedSort("one")).toEqual({ by: "Artist", reversed: true });
		expect(savedSort("two")).toEqual({ by: "Title", reversed: false });
		expect(savedSort("three")).toEqual({ by: "Playlist order", reversed: false });
		saveSort("one", { by: "Playlist order", reversed: false });
		expect(JSON.parse(saved.get("ssc:sort"))).toHaveLength(1);
		saved.set("ssc:sort", '[["one","Nonsense",true],7]');
		expect(savedSort("one").by).toBe("Playlist order");
	} finally {
		globalThis.localStorage = before;
	}
});
