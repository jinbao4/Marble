import { expect, test } from "bun:test";

test("lyrics are asked for once, ahead of time, only for songs, and again after a failure", async () => {
	globalThis.$state ??= (value) => value;
	const previous = globalThis.window;
	const asked = [];
	let fail = false;
	globalThis.window = { __TAURI_INTERNALS__: { invoke: async (command, { title }) => {
		asked.push(title);
		if (fail) throw { kind: "network", message: "offline" };
		return { plain: "la", synced: null };
	} } };
	try {
		const { loadLyrics, warmLyrics } = await import("../src/lib/lyricsCache.ts");
		const song = (title) => ({ uri: `spotify:track:${title}`, title });
		warmLyrics(song("a"), song("b"), { uri: "spotify:episode:c", title: "c" }, undefined);
		expect((await loadLyrics(song("a"))).plain).toBe("la");
		expect(asked).toEqual(["a", "b"]);
		fail = true;
		expect(await loadLyrics(song("d")).catch(() => "failed")).toBe("failed");
		fail = false;
		expect((await loadLyrics(song("d"))).plain).toBe("la");
	} finally {
		globalThis.window = previous;
	}
});
