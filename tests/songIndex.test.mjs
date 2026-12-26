import { expect, test } from "bun:test";

test("the song list reads each playlist once, gives up on trouble and forgets on sign-out", async () => {
	const previous = { state: globalThis.$state, window: globalThis.window, timeout: globalThis.setTimeout };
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
		globalThis.setTimeout = previous.timeout;
	}
});
