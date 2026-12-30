// Data shared with Rust. Keep in step with src-tauri/src/models.rs.
export interface Track {
	uri: string;
	title: string;
	artist: string;
	album: string;
	durationMs: number;
	artwork: string | null;
	explicit?: boolean;
	artists?: Link[];
	albumUri?: string | null;
	/** Its row in a playlist, which can hold the same song twice. */
	uid?: string;
}

export interface Link {
	uri: string;
	name: string;
}

export interface Album extends Link {
	kind: "Album" | "Single" | "EP" | "Compilation";
	image: string | null;
	year: string;
	artists: Link[];
}

export interface Artist extends Link {
	image: string | null;
}

export interface SearchResults {
	songs: Track[];
	artists: Artist[];
	albums: Album[];
	playlists: Playlist[];
}

export interface Library {
	playlists: Playlist[];
	albums: Album[];
	artists: Artist[];
}

export interface NewRelease {
	album: Album;
	/** Not seen before in Spotify either. */
	fresh: boolean;
}

export interface ArtistDetail {
	artist: Artist;
	/** The wide picture for the top of the page. Not every artist has one. */
	banner?: string | null;
	monthlyListeners: number | null;
	/** Most popular first. */
	popular: Track[];
	/** Newest first. */
	albums: Album[];
	appearsOn?: Album[];
	related?: Artist[];
	about?: string | null;
	/** Spotify's own label for an artist who isn't a real person. */
	ai?: "confirmed" | "likely" | null;
}

export interface AlbumDetail {
	album: Album;
	tracks: Track[];
}

export interface Playlist {
	uri: string;
	name: string;
	description: string;
	image: string | null;
	/** The folders it's in, outermost first. */
	folders?: Link[];
	/** Whether you may add, remove and move its songs. */
	editable?: boolean;
	owner?: string;
}

export interface NowPlaying {
	track: Track;
	playing: boolean;
	positionMs: number;
	volume: number;
	shuffle: boolean;
	repeat: boolean;
}

export interface Lyrics {
	synced: string | null;
	plain: string | null;
}

export type AppError = {
	kind: "not_implemented" | "session_ended" | "invalid_input" | "track_unavailable" | "network" | "other";
	message: string;
} | { kind: "playback_limited"; message: { seconds: number; estimated: boolean } };

export interface Podcast extends Link {
	publisher: string;
	description: string;
	image: string | null;
}

export interface Episode extends Link {
	image: string | null;
	durationMs: number;
	released: string;
	/** How far you got, as Spotify knows it. */
	playedMs?: number;
	finished?: boolean;
}

/** A podcast episode kept on this computer. */
export interface Saved extends Track {
	bytes: number;
}

/** Your own songs, and the name of the folder they're in. */
export interface Music {
	folder: string;
	songs: Track[];
}

export interface EpisodePage {
	episodes: Episode[];
	total: number | null;
	nextOffset: number | null;
}

export interface Credits {
	groups: { role: string; people: { name: string; uri: string | null }[] }[];
	/** Labels, such as "Columbia". */
	sources: string[];
	/** What Spotify says about AI in this song. */
	ai?: { label: string; summary: string } | null;
}

export interface Preview {
	track: Track;
	/** An https address of an MP3 or M4A on scdn.co or spotifycdn.com. */
	clip: string;
}

export interface Genre extends Link {
	/** `#rrggbb` */
	colour: string;
	image: string | null;
}

export interface GenrePage {
	genre: Genre;
	sections: { title: string; playlists: Playlist[] }[];
}

export interface Device {
	id: string;
	name: string;
	kind: "Computer" | "Phone" | "Speaker" | "TV";
	active: boolean;
	here: boolean;
}

/** Where a protected song's audio is, for Widevine. Each segment is its size in bytes and its length in `timescale` units. */
export interface Segments {
	urls: string[];
	/** Tells Widevine which key the song needs, in base64. */
	pssh: string;
	/** Where the first segment starts. What's before it describes the audio. */
	start: number;
	timescale: number;
	segments: [size: number, duration: number][];
}
