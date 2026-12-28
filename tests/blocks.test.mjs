import { expect, test } from "bun:test";
import { Queue } from "../src/lib/queue";

const id = (letter) => letter.repeat(22);
const artist = (letter) => ({ uri: `spotify:artist:${id(letter)}`, name: letter });
const song = (uri, ...artists) => ({ uri, title: uri, artist: "", artists });

async function load() {
	globalThis.$state ??= (value) => value;
	const { artistIds, blocks } = await import("../src/lib/blocks.svelte.ts");
	const { preferences } = await import("../src/lib/preferences.svelte.ts");
	return { artistIds, blocks, preferences };
}

test("a blocked song or artist is skipped until it's allowed again", async () => {
	const { blocks } = await load();
	const bad = song("spotify:track:one", artist("a"), artist("b"));
	expect(blocks.has(bad)).toBe(false);
	blocks.set(artist("b"), true);
	expect(blocks.has(bad)).toBe(true);
	expect(blocks.has(song("spotify:track:two", artist("a")))).toBe(false);
	blocks.set(artist("b"), false);
	blocks.set({ uri: bad.uri, name: "One" }, true);
	expect(blocks.has(bad)).toBe(true);
	expect(blocks.has({ uri: "file" })).toBe(false);
	blocks.set({ uri: bad.uri, name: "One" }, false);
	expect(blocks.entries).toHaveLength(0);
});

test("the AI list only counts while it's on, and an artist on it can be allowed", async () => {
	const { artistIds, blocks, preferences } = await load();
	const csv = `artist,id\nPlain,${id("c")}\n"Commas, too",${id("d")}\r\nBroken,nope\n`;
	expect(artistIds(csv)).toEqual([id("c"), id("d")]);
	const real = globalThis.fetch;
	let asked = 0;
	globalThis.fetch = async () => { asked++; return new Response(csv); };
	try {
		await blocks.refreshAi(1e12);
		await blocks.refreshAi(1e12 + 1000);
		expect(asked).toBe(1);
		const made = song("spotify:track:ai", artist("d"));
		expect(blocks.has(made)).toBe(false);
		// The tag doesn't need skipping to be on, and has its own switch.
		expect(blocks.tagged(made)).toBe(true);
		expect(blocks.tagged(song("spotify:track:person", artist("a")))).toBe(false);
		preferences.values.tagAi = false;
		expect(blocks.tagged(made)).toBe(false);
		preferences.values.tagAi = true;
		preferences.values.skipAi = true;
		expect(blocks.has(made)).toBe(true);
		blocks.set(artist("d"), false);
		expect(blocks.has(made)).toBe(false);
		blocks.set(artist("d"), true);
		expect(blocks.has(made)).toBe(true);
		// A failed update keeps the copy that's already here.
		globalThis.fetch = async () => new Response("", { status: 500 });
		await blocks.refreshAi(1e12 + 2 * 24 * 60 * 60 * 1000);
		expect(blocks.aiStatus).toBe("failed");
		expect(blocks.has(made)).toBe(true);
	} finally {
		globalThis.fetch = real;
		preferences.values.skipAi = false;
	}
});

test("the queue passes over skipped songs both ways and stops when nothing is left", () => {
	const queue = (at) => Queue.from(["A", "x", "B", "x"].map((uri) => ({ uri })), at, "");
	const skip = ({ uri }) => uri === "x";
	expect(queue(0).adjacent(1, false, skip)).toBe(2);
	expect(queue(2).adjacent(-1, false, skip)).toBe(0);
	expect(queue(2).adjacent(1, false, skip)).toBe(-1);
	expect(queue(2).adjacent(1, true, skip)).toBe(0);
	expect(queue(0).adjacent(1, true, () => true)).toBe(-1);
	expect(Queue.from([{ uri: "A" }], 0, "").adjacent(1, true)).toBe(0);
	expect(new Queue().adjacent(1, true)).toBe(-1);
});
