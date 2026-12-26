/** The open.spotify.com address of a song, album, artist, playlist, podcast or episode. */
export function spotifyLink(uri: string): string | null {
	const [, kind, id] = uri.match(/^spotify:(track|album|artist|playlist|show|episode):([a-zA-Z0-9]+)$/) ?? [];
	return kind ? `https://open.spotify.com/${kind}/${id}` : null;
}
