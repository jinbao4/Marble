import { expect, test } from "bun:test";

test("the song list reads each playlist once, gives up on trouble and forgets on sign-out", async () => {
	const previous = { state: globalThis.$state, window: globalThis.window, timeout: globalThis.setTimeout, indexedDB: globalThis.indexedDB };
	globalThis.$state = Object.assign((value) => value, { raw: (value) => value });
	const { setTimeout } = globalThis;
	globalThis.setTimeout = (done, ms) => setTimeout(done, ms === 200 ? 0 : ms);
	const asked = [];
	let broken = false;
	globalThis.window = { __TAURI_INTERNALS__: { invoke: async (command, { uri }) => {
		asked.push(uri);
		if (broken || uri === "gone") throw { kind: "network", message: "no" };
		return { playlist: { uri, name: uri }, tracks: [{ uri: `song-${uri}`, title: uri, artist: "", album: "" }] };
	} } };
	try {
		const { songIndex } = await import(`../src/lib/songIndex.svelte.ts?${Math.random()}`);
		const library = ["a", "gone", "b"].map((uri) => ({ uri, name: uri }));
		// Without an account there's nothing to read.
		await songIndex.open("", library);
		expect(asked).toEqual([]);
		await Promise.all([songIndex.open("me", library), songIndex.open("me", library)]);
		expect(asked).toEqual(["a", "gone", "b"]);
		expect(songIndex.missing).toBe(1);
		expect(songIndex.lists.map((list) => list.playlist.name)).toEqual(["a", "b"]);
		expect(songIndex.progress).toBeNull();
		// Only what's missing is asked for again.
		asked.length = 0;
		await songIndex.open("me", library);
		expect(asked).toEqual(["gone"]);
		// Learning the very same songs again changes nothing, so a page that follows the lists can rest.
		const list = { playlist: { uri: "a", name: "a" }, tracks: [] };
		let saved = 0;
		globalThis.indexedDB = { open: () => (saved++, {}) };
		songIndex.learn("a", list);
		songIndex.learn("a", { ...list });
		expect(saved).toBe(1);
		songIndex.learn("a", { ...list, tracks: [] });
		expect(saved).toBe(2);
		globalThis.indexedDB = previous.indexedDB;
		// Someone else starts from nothing, and two failures in a row are enough.
		asked.length = 0;
		broken = true;
		await songIndex.open("someone", library);
		expect(asked).toEqual(["a", "gone"]);
		expect(songIndex.missing).toBe(3);
		// Signing out in the middle stops it.
		asked.length = 0;
		broken = false;
		const reading = songIndex.open("me", library);
		songIndex.clear();
		await reading;
		expect(asked.length).toBeLessThanOrEqual(1);
		expect(songIndex.progress).toBeNull();
	} finally {
		globalThis.$state = previous.state;
		globalThis.window = previous.window;
		globalThis.indexedDB = previous.indexedDB;
		globalThis.setTimeout = previous.timeout;
	}
});
