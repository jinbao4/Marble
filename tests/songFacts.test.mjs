import { expect, test } from "bun:test";
import { songFacts } from "../src/lib/songFacts.ts";

const songs = (count, minutes) => Array.from({ length: count }, () => ({ durationMs: minutes * 60_000 }));
const facts = (...of) => songFacts(songs(...of)).map((fact) => fact.replaceAll("\u00a0", " "));

test("a list says how many songs it has and how long they last", () => {
	expect(facts(1, 3)).toEqual(["1 song", "3 min"]);
	expect(facts(36, 3)).toEqual(["36 songs", "1 hr 48 min"]);
	expect(facts(1200, 2)).toEqual(["1,200 songs", "40 hr"]);
	expect(facts(1, 0.1)).toEqual(["1 song", "1 min"]);
	expect(facts(0, 0)).toEqual(["0 songs"]);
});
