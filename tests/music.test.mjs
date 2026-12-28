import { afterAll, expect, test } from "bun:test";

const previous = Object.fromEntries(["$state", "window", "isTauri"].map((name) => [name, globalThis[name]]));
afterAll(() => Object.assign(globalThis, previous));
globalThis.$state = Object.assign((value) => value, { raw: (value) => value });
let answers = {};
globalThis.isTauri = true;
globalThis.window = { __TAURI_INTERNALS__: {
	invoke: async (name) => answers[name](),
	convertFileSrc: (path, protocol) => `${protocol}://localhost/${path}`,
} };
const { filterSongs, myMusic } = await import("../src/lib/music.svelte.ts");
const { isLocal, songType } = await import("../src/lib/localFiles.svelte.ts");

const song = (title, artist = "Someone", album = "", cover = false) => ({ uri: `marble:song:${title}.mp3`, title, artist, album, durationMs: 1000, cover });

test("the music folder is read, changed and forgotten", async () => {
	answers = { music: () => null, choose_music: () => null, forget_music: () => null };
	await myMusic.load();
	expect(myMusic.folder).toBeNull();
	// Closing the window without picking keeps what was there.
	expect(await myMusic.choose()).toBe(false);
	answers.choose_music = () => ({ folder: "Mine", songs: [song("a", "Someone", "", true), song("b")] });
	expect(await myMusic.choose()).toBe(true);
	expect(myMusic.folder).toBe("Mine");
	expect(myMusic.songs.map(({ artwork }) => artwork)).toEqual(["marble://localhost/a.mp3", null]);
	expect(await (answers.choose_music = () => null, myMusic.choose())).toBe(false);
	expect(myMusic.songs.length).toBe(2);
	// A folder that can't be read says so, and trying again works.
	answers.music = () => { throw { kind: "other", message: "Not there" }; };
	await expect(myMusic.load()).rejects.toMatchObject({ message: "Not there" });
	expect(myMusic.loading).toBe(false);
	await myMusic.forget();
	expect([myMusic.folder, myMusic.songs.length]).toEqual([null, 0]);
});

test("finding a song looks at its title, artist and album", () => {
	const songs = [song("Halo", "Beyoncé", "Sasha"), song("Song 2", "Blur"), song("Don’t Stop", "Someone")];
	const titles = (wanted) => filterSongs(songs, wanted).map(({ title }) => title);
	expect(titles("  ")).toHaveLength(3);
	expect(titles("beyonce halo")).toEqual(["Halo"]);
	expect(titles("sasha")).toEqual(["Halo"]);
	expect(titles("dont")).toEqual(["Don’t Stop"]);
	expect(titles("nothing")).toEqual([]);
});

test("songs from the folder count as your own files", () => {
	expect([isLocal("marble:song:a.mp3"), isLocal("blob:x"), isLocal("spotify:track:x"), isLocal()]).toEqual([true, true, false, false]);
	expect([songType("marble:song:a.flac"), songType("marble:song:a.xyz")]).toEqual(["audio/flac", ""]);
});
