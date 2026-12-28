<script lang="ts">
	import Browse from "$lib/components/Browse.svelte";
	import PodcastSearch from "$lib/components/PodcastSearch.svelte";
	import LikeButton from "$lib/components/LikeButton.svelte";
	import AlbumLink from "$lib/components/AlbumLink.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import { errorText, search } from "$lib/api";
	import { playTrack, prepareTrack } from "$lib/actions";
	import Artwork from "$lib/components/Artwork.svelte";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { blocks } from "$lib/blocks.svelte";
	import { formatTime } from "$lib/lrc";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import AlbumTile from "$lib/components/AlbumTile.svelte";
	import ArtistTile from "$lib/components/ArtistTile.svelte";
	import OneLine from "$lib/components/OneLine.svelte";
	import PlaylistTile from "$lib/components/PlaylistTile.svelte";
	import { Button } from "$lib/components/ui/button";
	import { namesArtist, tidy } from "$lib/cleanSearch";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import TopResult from "$lib/components/TopResult.svelte";
	import type { SearchResults } from "$lib/types";
	import { ui } from "$lib/ui.svelte";

	const query = $derived(ui.query);
	// What Spotify said, and for which words.
	let found = $state.raw<{ query: string; results: SearchResults } | null>(null);
	const mine = $derived(new Set(spotifyData.library.map((playlist) => playlist.uri)));
	const results = $derived(found && tidy(found.results, mine, preferences.values.hideExplicitSearch));
	const artistFirst = $derived(!!found && namesArtist(found.query, found.results));
	const nothing = $derived(!!results && !results.songs.length && !results.artists.length && !results.albums.length && !results.playlists.length);
	// The best match gets its own box: the artist they named, or else the first song.
	const top = $derived(!results ? null : artistFirst ? results.artists[0] : results.songs[0] ?? null);
	const songs = $derived(results?.songs.filter((track) => track.uri !== top?.uri) ?? []);
	const artists = $derived(results?.artists.filter((artist) => artist.uri !== top?.uri) ?? []);
	const FEW = 4;
	let all = $state(false);
	const heading = "mb-1 text-xl font-bold tracking-tight";
	let error = $state<string | null>(null);
	let loading = $state(false);

	// Guards against an older, slower response overwriting a newer one.
	let seq = 0;
	let timer: ReturnType<typeof setTimeout> | undefined;

	function run(q: string) {
		const turn = ++seq;
		loading = true;
		error = null;
		search(q)
			.then((r) => {
				if (turn !== seq || q !== query.trim()) return;
				if (q !== found?.query) all = false;
				found = { query: q, results: r };
			})
			.catch((e) => {
				if (turn !== seq) return;
				found = null;
				error = errorText(e);
			})
			.finally(() => {
				if (turn === seq) loading = false;
			});
	}

	$effect(() => {
		const q = query.trim();
		clearTimeout(timer);
		if (!q || ui.podcastSearch || !player.signedIn) {
			seq++;
			found = null;
			error = null;
			loading = false;
			return;
		}
		timer = setTimeout(() => run(q), 250);
		return () => clearTimeout(timer);
	});
</script>

<h1 class={query.trim() ? "sr-only" : "mb-4 text-3xl font-extrabold tracking-tight"}>Search</h1>

<div class="flex gap-2" role="group" aria-label="Search type">
	{#each ["Music", "Podcasts"] as kind}
		<button
			class="bg-foreground/[0.08] aria-pressed:bg-foreground aria-pressed:text-background hover:bg-foreground/[0.14] rounded-lg px-4 py-1.5 text-sm font-medium transition-colors duration-200"
			aria-pressed={ui.podcastSearch === (kind === "Podcasts")}
			onclick={() => ui.podcastSearch = kind === "Podcasts"}>{kind}</button>
	{/each}
</div>

{#if !player.signedIn}
	<p class="text-muted-foreground mt-6 text-sm">Sign in to Spotify to search.</p>
{:else if ui.podcastSearch}
	<PodcastSearch query={query.trim()} />
{:else if error}
	<p role="alert" class="text-destructive mt-6 text-sm">{error}</p>
{:else if !query.trim()}
	<Browse />
{:else if !results}
	<div class="-mx-2 mt-4" role="status" aria-label="Searching">
		{#each { length: 8 }, i (i)}
			<div class="flex items-center gap-3 p-2">
				<Skeleton class="size-11" />
				<div class="flex-1 space-y-2"><Skeleton class="h-3 w-1/3" /><Skeleton class="h-2.5 w-1/5" /></div>
			</div>
		{/each}
	</div>
{:else if nothing}
	<p class="text-muted-foreground mt-6 text-sm">Nothing found.</p>
{:else}
	<div class="mt-5 space-y-8 transition-opacity duration-200 @3xl:space-y-10 {loading ? 'opacity-60' : ''}">
		<div class="grid gap-8 {top && songs.length ? '@3xl:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] @3xl:gap-6' : ''}">
			{#if top}
				<section class="min-w-0">
					<h2 class="mb-3 text-xl font-bold tracking-tight">Top result</h2>
					<TopResult result={top} />
				</section>
			{/if}
			{#if songs.length}
				<section class="min-w-0">
					<h2 class={heading}>Songs</h2>
					<ul class="-mx-2 mt-2">
						{#each all ? songs : songs.slice(0, FEW) as track (track.uri)}
							<li class="hover:bg-accent flex items-center rounded-lg pr-1 {blocks.has(track) ? 'opacity-45' : ''}">
								<div class="group relative flex min-w-0 flex-1 items-center gap-3 rounded-lg p-2 text-left text-sm">
									<button class="focus-visible:ring-ring/50 absolute inset-0 rounded-lg outline-none focus-visible:ring-3"
										aria-label={`Play ${track.title} by ${track.artist}${track.explicit ? ", explicit" : ""}`}
										{@attach prepareTrack(track)}
										onclick={() => playTrack(track)}></button>
									<Artwork small src={track.artwork} class="pointer-events-none size-11" />
									<span class="pointer-events-none relative min-w-0 flex-1">
										<span class="block truncate font-medium {player.now?.track.uri === track.uri ? 'text-primary' : ''}">
											{track.title}
										</span>
										<span class="text-muted-foreground block truncate"><SongBadges {track} /><ArtistLinks {track} />{#if track.album}{" · "}<AlbumLink {track} text={track.album} />{/if}</span>
									</span>
									<span class="text-muted-foreground pointer-events-none relative hidden tabular-nums @sm:block">{formatTime(track.durationMs)}</span>
								</div>
								<LikeButton {track} />
								<QueueActions {track} />
							</li>
						{/each}
					</ul>
					{#if songs.length > FEW}
						<Button variant="ghost" class="text-muted-foreground mt-2 -ml-2.5" onclick={() => (all = !all)}>{all ? "Show less" : "See more"}</Button>
					{/if}
				</section>
			{/if}
		</div>
		{#if artists.length}
			<section>
				<h2 class={heading}>Artists</h2>
				<OneLine items={artists}>{#snippet tile(artist)}<ArtistTile {artist} />{/snippet}</OneLine>
			</section>
		{/if}
		{#if results.albums.length}
			<section>
				<h2 class={heading}>Albums</h2>
				<OneLine items={results.albums}>{#snippet tile(album)}<AlbumTile {album} by />{/snippet}</OneLine>
			</section>
		{/if}
		{#if results.playlists.length}
			<section>
				<h2 class={heading}>Playlists</h2>
				<OneLine items={results.playlists}>{#snippet tile(playlist)}<PlaylistTile {playlist} subtitle={playlist.owner ? `By ${playlist.owner}` : "Playlist"} />{/snippet}</OneLine>
			</section>
		{/if}
	</div>
{/if}
