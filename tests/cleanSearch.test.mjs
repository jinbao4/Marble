import { expect, test } from "bun:test";
import { copies, namesArtist, tidy } from "../src/lib/cleanSearch.ts";

const cover = (id, size = "00001e02") => `https://i.scdn.co/image/ab67616d${size}${id}`;
const song = { uri: "s", title: "Yo Voy (feat. Daddy Yankee)", artist: "Zion & Lennox, Daddy Yankee", artwork: cover("aaaa1111") };
const list = (name, rest = {}) => ({ uri: name, name, description: "", image: null, ...rest });

test("playlists that pretend to be the song are hidden", () => {
	for (const name of ["Yo Voy (feat. Daddy Yankee)", "yo voy", "YO VOY - Zion & Lennox", "Yo Voy Remix", "yo voy daddy yankee lyrics"]) expect(copies(list(name), [song])).toBe(true);
	expect(copies(list("Chill", { image: cover("aaaa1111", "0000b273") }), [song])).toBe(true);
});

test("real playlists stay", () => {
	for (const name of ["Reggaeton Classics", "This Is Daddy Yankee", "Yo Voy A Bailar En Verano", "Party"]) expect(copies(list(name), [song])).toBe(false);
	expect(copies(list("Chill", { image: cover("bbbb2222") }), [song])).toBe(false);
	expect(copies(list("Chill", { image: "https://mosaic.scdn.co/300/abc" }), [{ ...song, artwork: null }])).toBe(false);
});

test("your own and Spotify's playlists are never hidden, and explicit songs only when asked", () => {
	const found = { songs: [{ ...song, explicit: true }], artists: [{ uri: "a", name: "Beyoncé" }], albums: [], playlists: [list("yo voy"), list("Yo Voy Radio", { owner: "Spotify" }), list("Yo Voy mix")] };
	expect(tidy(found, new Set(["yo voy"]), false).playlists.map(({ name }) => name)).toEqual(["yo voy", "Yo Voy Radio"]);
	expect(tidy(found, new Set(), false).songs.length).toBe(1);
	expect(tidy(found, new Set(), true).songs.length).toBe(0);
	expect(namesArtist("beyonce ", found)).toBe(true);
	expect(namesArtist("beyonce halo", found)).toBe(false);
});
