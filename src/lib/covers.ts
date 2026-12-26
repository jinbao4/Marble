// Spotify keeps every cover in a few sizes. A list only needs the smallest, which takes
// about a twentieth of the memory of the one used for cards.
export function smallCover(src: string) {
	return src
		.replace("//i.scdn.co/image/ab67616d00001e02", "//i.scdn.co/image/ab67616d00004851")
		.replace("//mosaic.scdn.co/300/", "//mosaic.scdn.co/60/");
}
