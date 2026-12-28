import { expect, test } from "bun:test";
import { collectSongs, findNamed, findSongs, match, placeNames, plain, shuffled, playlistFinder } from "../src/lib/finder.ts";

const song = (title, artist = "Someone", album = "") => ({ uri: `song:${title}:${artist}`, title, artist, album });
const list = (name, ...tracks) => ({ playlist: { uri: name, name }, tracks });
const titles = (found) => found.map(({ item }) => item.track.title);

test("accents, capitals and punctuation don't matter", () => {
	expect(plain("Beyoncé — Don’t (Remix)")).toBe("beyonce dont remix");
	expect(plain("夜に駆ける!")).toBe(plain("夜に駆ける"));
	const songs = collectSongs([list("a", song("Déjà Vu", "Beyoncé"))]);
	expect(titles(findSongs(songs, "deja beyonce", 5))).toEqual(["Déjà Vu"]);
	expect(findSongs(songs, "  !? ", 5)).toEqual([]);
});

test("closer matches come first, and titles beat artists", () => {
	const songs = collectSongs([list("a",
		song("Overload"), song("Other", "Love"), song("Big Love"), song("Lovely Day"), song("Love"), song("Glove"))]);
	expect(titles(findSongs(songs, "love", 9))).toEqual(["Love", "Lovely Day", "Big Love", "Other", "Glove"]);
	expect(findSongs(songs, "love", 2)).toHaveLength(2);
	expect(match("lo da", "lovely day")).toBe(2);
	expect(match("nope", "lovely day")).toBe(0);
});

test("a song in several playlists shows once and knows where it is", () => {
	const shared = song("Shared");
	const songs = collectSongs([
		list("one", song("First"), shared, shared), list("two", shared), list("three", shared), list("four", song("Last"), shared),
	]);
	expect(songs).toHaveLength(3);
	const found = songs.find((s) => s.track === shared);
	expect(found.places.map(({ list, row }) => [list.playlist.name, row])).toEqual([["one", 1], ["two", 0], ["three", 0], ["four", 1]]);
	expect(placeNames(found)).toBe("one, two and 2 more");
	expect(placeNames(songs[0])).toBe("one");
});

test("playlists and themes are found by name", () => {
	const items = [{ name: "gym v2" }, { name: "Rosé Pine" }, { name: "GP2 Engine" }];
	expect(findNamed(items, "rose", 5)[0].item.name).toBe("Rosé Pine");
	expect(findNamed(items, "g", 5).map(({ item }) => item.name)).toEqual(["gym v2", "GP2 Engine"]);
});

test("shuffling everything gives each song at most once", () => {
	const songs = collectSongs([list("a", ...Array.from({ length: 50 }, (_, i) => song(`${i}`)))]);
	const picked = shuffled(songs, 20);
	expect(new Set(picked.map((t) => t.uri)).size).toBe(20);
	expect(shuffled(songs, 500)).toHaveLength(50);
	expect(shuffled([], 5)).toEqual([]);
	expect(songs[0].track.title).toBe("0");
});

test("ten thousand songs are searched well within a frame or two", () => {
	const songs = collectSongs([list("a", ...Array.from({ length: 10_000 }, (_, i) => song(`Song number ${i}`, `Artist ${i % 300}`)))]);
	const start = performance.now();
	findSongs(songs, "number 77 art", 20);
	expect(performance.now() - start).toBeLessThan(60);
});

test("finds every playlist with a song, including another release of it", () => {
	const track = { uri: "single", title: "Song", artist: "Artist" };
	const list = (name, ...tracks) => ({ playlist: { uri: name, name }, tracks });
	const lists = [list("one", track), list("two", { ...track, uri: "album" }), list("cover", { ...track, uri: "z", artist: "Other" })];
	expect(playlistFinder(lists)(track).map(({ name }) => name)).toEqual(["one", "two"]);
});

test("a playlist shows once per song, however often the song or the playlist comes up", () => {
	const track = song("Twice");
	expect(playlistFinder([list("one", track, track), list("two", track), list("one", track)])(track).map(({ uri }) => uri)).toEqual(["one", "two"]);
});
