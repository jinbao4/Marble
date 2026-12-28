import { expect, test } from "bun:test";
import { bestVoice, planSet, spoken } from "../src/lib/dj.ts";

const song = (name, artist = name) => ({ uri: `spotify:track:${name}`, title: name, artist, album: "", durationMs: 1, artwork: null });
const songs = (prefix, count) => Array.from({ length: count }, (_, i) => song(`${prefix}${i}`));
const steady = () => 0.4;

test("a set mixes likes, mixes and what's been on, and never repeats a song", () => {
	const liked = songs("L", 100);
	const mixes = [{ name: "Daily Mix 1", tracks: [...liked.slice(0, 5), ...songs("A", 20)] }, { name: "Daily Mix 2", tracks: songs("B", 20) }];
	const set = planSet({ liked, recent: songs("R", 10), mixes }, undefined, steady);
	expect(set.map(({ name }) => name)).toEqual(["New in your likes", "Daily Mix 1", "From a while back", "Daily Mix 2", "On lately"]);
	const uris = set.flatMap(({ tracks }) => tracks.map(({ uri }) => uri));
	expect(uris.length).toBe(20);
	expect(new Set(uris).size).toBe(20);
	expect(set[2].tracks.every(({ title }) => Number(title.slice(1)) >= 50)).toBe(true);
	expect(set[0].line).toStartWith("Hey, it’s your Marble DJ.");
	expect(set[1].line).not.toContain("Marble DJ");
	for (const { line, tracks } of set) expect(line).toEndWith(`First up, ${tracks[0].title} by ${tracks[0].artist}.`);
});

test("a set leaves out songs you never play, podcasts and files, and too much of one artist", () => {
	const liked = [song("no"), ...["a", "b", "c", "d"].map((name) => song(name, "Same, Guest")), song("e"), { ...song("x"), uri: "blob:x" }, { ...song("y"), uri: "spotify:episode:y" }];
	const [block, ...rest] = planSet({ liked, recent: [], mixes: [] }, ({ title }) => title === "no", steady);
	expect(rest).toEqual([]);
	expect(block.tracks.length).toBe(3);
	expect(block.tracks.filter(({ artist }) => artist.startsWith("Same")).length).toBe(2);
	expect(block.tracks.some(({ title }) => ["no", "x", "y"].includes(title))).toBe(false);
	expect(planSet({ liked: [song("one")], recent: [], mixes: [] })).toEqual([]);
});

test("titles are said the way people say them", () => {
	expect(spoken("Broken Hearts (feat. Someone)")).toBe("Broken Hearts");
	expect(spoken("Song 2 - 2012 Remaster")).toBe("Song 2");
	expect(spoken("(What's the Story)")).toBe("(What's the Story)");
	expect(spoken("Anti-Hero")).toBe("Anti-Hero");
});

test("the DJ uses the best English voice that works on this computer", () => {
	const voice = (name, lang = "en-US", localService = true) => ({ name, lang, localService, default: false });
	const plain = [voice("Fred"), voice("Samantha"), voice("Thomas", "fr-FR")];
	expect(bestVoice(plain).name).toBe("Samantha");
	expect(bestVoice([...plain, voice("Ava (Premium)"), voice("Zoe (Enhanced)")]).name).toBe("Ava (Premium)");
	expect(bestVoice([voice("Online", "en-US", false), voice("Thomas", "fr-FR")])).toBeUndefined();
});
