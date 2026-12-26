const SPARE = 14;
const STEP = 8;

/**
 * Which rows of a long list to build: the ones on screen and some either side.
 * `top` is how far the list's start is above the top of the view, in pixels.
 */
export function rowsInView(top: number, view: number, height: number, count: number) {
	// Whole steps, so a small scroll changes nothing.
	const from = Math.floor((top / height - SPARE) / STEP) * STEP;
	const to = Math.ceil(((top + view) / height + SPARE) / STEP) * STEP;
	const first = Math.min(Math.max(0, from), count);
	return { first, last: Math.max(first, Math.min(to, count)) };
}
