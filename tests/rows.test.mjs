import { expect, test } from "bun:test";
import { rowsInView } from "../src/lib/rows.ts";

test("a long list only builds the rows near the screen", () => {
	const at = (top) => rowsInView(top, 700, 56, 800);
	// Everything on screen is always built, wherever it's scrolled to.
	for (let top = -400; top <= 800 * 56; top += 97) {
		const { first, last } = at(top);
		expect(first).toBeLessThanOrEqual(Math.max(0, Math.floor(top / 56)));
		expect(last).toBeGreaterThanOrEqual(Math.min(800, Math.ceil((top + 700) / 56)));
		expect(last - first).toBeLessThanOrEqual(60);
	}
	expect(at(-400).first).toBe(0);
	expect(at(800 * 56).last).toBe(800);
	expect(at(4000)).toEqual(at(4010));
});

test("short and empty lists are built whole", () => {
	expect(rowsInView(0, 700, 56, 5)).toEqual({ first: 0, last: 5 });
	expect(rowsInView(0, 700, 56, 0)).toEqual({ first: 0, last: 0 });
	// The list can get shorter while it's scrolled far down.
	expect(rowsInView(9000, 700, 56, 3)).toEqual({ first: 3, last: 3 });
});
