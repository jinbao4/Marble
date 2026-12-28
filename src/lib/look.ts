/** Looks that several components share. */

/** A cover with a name under it. */
export const tile =
	"group hover:bg-foreground/[0.06] focus-visible:ring-ring/50 flex min-w-0 flex-col gap-3 rounded-xl p-3 transition-colors duration-200 outline-none focus-visible:ring-3";
export const tileCover = "w-full shadow-lg shadow-black/20 transition-[filter] duration-200 group-hover:brightness-110";

/** A box that lets the colour behind it through. */
export const card = "bg-foreground/[0.07] hover:bg-foreground/[0.12] transition-colors duration-200";

/** The end of a list fades out, so no row is cut in half. The list needs `pb-8` to scroll clear of it. */
export const fadeEnd = "[mask-image:linear-gradient(#000_calc(100%-2rem),#0000)]";

/** Dropdowns in Settings are one width, so they line up. */
export const field = "min-w-46";
