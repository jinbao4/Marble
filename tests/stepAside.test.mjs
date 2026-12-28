import { describe, expect, test } from "bun:test";
import { StepAside } from "../src/lib/stepAside";

const VIDEO = 7;
const run = (aside, steps) => steps.map(([apps, playing]) => aside.check(apps, playing));
const times = (n, step) => Array.from({ length: n }, () => step);

describe("stepping aside for a video", () => {
	test("pauses once a video has really started, then carries on a little after it ends", () => {
		const aside = new StepAside();
		expect(run(aside, [[[], true], [[VIDEO], true], [[VIDEO], true]])).toEqual([null, null, "pause"]);
		expect(run(aside, times(3, [[VIDEO], false]))).toEqual([null, null, null]);
		expect(run(aside, times(5, [[], false]))).toEqual([null, null, null, null, "resume"]);
		expect(run(aside, times(20, [[], false]))).toEqual(times(20, null));
	});
	test("a notification sound changes nothing", () => {
		const aside = new StepAside();
		expect(run(aside, [[[], true], [[3], true], [[], true], [[3], true], [[], true]])).toEqual(times(5, null));
	});
	test("pausing the video for a moment doesn't bring the music back", () => {
		const aside = new StepAside();
		run(aside, [[[], true], [[VIDEO], true], [[VIDEO], true]]);
		expect(run(aside, [...times(4, [[], false]), [[VIDEO], false], ...times(4, [[], false])])).toEqual(times(9, null));
	});
	test("pressing play during a video keeps both, until another one starts", () => {
		const aside = new StepAside();
		run(aside, [[[], true], [[VIDEO], true], [[VIDEO], true], [[VIDEO], false]]);
		expect(run(aside, times(10, [[VIDEO], true]))).toEqual(times(10, null));
		expect(aside.waiting).toBe(false);
		// That video ended, and a new one began.
		expect(run(aside, [[[], true], [[VIDEO], true], [[VIDEO], true]])).toEqual([null, null, "pause"]);
	});
	test("music you paused yourself stays paused", () => {
		const aside = new StepAside();
		run(aside, [[[], true], [[], false]]);
		expect(run(aside, [...times(4, [[VIDEO], false]), ...times(10, [[], false])])).toEqual(times(14, null));
	});
});
