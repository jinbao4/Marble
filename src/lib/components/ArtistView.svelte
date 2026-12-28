<script lang="ts">
	import AlbumTile from "$lib/components/AlbumTile.svelte";
	import ArtistTile from "$lib/components/ArtistTile.svelte";
	import OneLine from "$lib/components/OneLine.svelte";
	import DetailHeader from "$lib/components/DetailHeader.svelte";
	import PageActions from "$lib/components/PageActions.svelte";
	import PlayAll from "$lib/components/PlayAll.svelte";
	import TrackRows from "$lib/components/TrackRows.svelte";
	import { Button } from "$lib/components/ui/button";
	import { TrackSet } from "$lib/trackSet.svelte";
	import type { ArtistDetail } from "$lib/types";

	let { detail }: { detail: ArtistDetail } = $props();

	const set = new TrackSet(() => ({ uri: detail.artist.uri, tracks: detail.popular }));
	const sections = $derived([
		{ title: "Albums", albums: detail.albums.filter((a) => a.kind === "Album" || a.kind === "Compilation") },
		{ title: "Singles and EPs", albums: detail.albums.filter((a) => a.kind === "Single" || a.kind === "EP") },
	]);
	let all = $state(false);
	let more = $state(false);
</script>

<DetailHeader image={detail.artist.image} banner={detail.banner} kind="Artist" title={detail.artist.name} round>
	{#if detail.monthlyListeners !== null}
		<p class="text-sm font-medium">{detail.monthlyListeners.toLocaleString()} monthly listeners</p>
	{/if}
	{#if detail.ai}<p class="text-muted-foreground mt-1 text-sm">{detail.ai === "confirmed" ? "Spotify says this artist is AI." : "Spotify says this artist is likely AI."}</p>{/if}
</DetailHeader>

{#if detail.popular.length}
	<PlayAll {set} name={detail.artist.name}><PageActions uri={detail.artist.uri} name={detail.artist.name} item={detail.artist} /></PlayAll>
	<h2 class="mb-3 text-xl font-bold tracking-tight">Popular</h2>
	<TrackRows {set} limit={all ? 10 : 5} />
	{#if detail.popular.length > 5}
		<Button variant="ghost" class="text-muted-foreground mt-2" onclick={() => (all = !all)}>
			{all ? "Show less" : "See more"}
		</Button>
	{/if}
{/if}

{#each sections as { title, albums } (title)}
	{#if albums.length}
		<section class="mt-8 @3xl:mt-10">
			<h2 class="mb-1 text-xl font-bold tracking-tight">{title}</h2>
			<div class="-mx-3 grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] @3xl:grid-cols-[repeat(auto-fill,minmax(10rem,1fr))]">
				{#each albums as album (album.uri)}<AlbumTile {album} />{/each}
			</div>
		</section>
	{/if}
{/each}

{#if detail.appearsOn?.length}
	<section class="mt-8 @3xl:mt-10">
		<h2 class="mb-1 text-xl font-bold tracking-tight">Appears on</h2>
		<OneLine items={detail.appearsOn}>{#snippet tile(album)}<AlbumTile {album} by />{/snippet}</OneLine>
	</section>
{/if}

{#if detail.related?.length}
	<section class="mt-8 @3xl:mt-10">
		<h2 class="mb-1 text-xl font-bold tracking-tight">Similar artists</h2>
		<OneLine items={detail.related}>{#snippet tile(artist)}<ArtistTile {artist} />{/snippet}</OneLine>
	</section>
{/if}

{#if detail.about}
	<section class="mt-8 max-w-prose @3xl:mt-10">
		<h2 class="mb-2 text-xl font-bold tracking-tight">About</h2>
		<p class="text-muted-foreground text-sm leading-relaxed whitespace-pre-line {more ? '' : 'line-clamp-4'}">{detail.about}</p>
		{#if detail.about.length > 280}<Button variant="ghost" class="text-muted-foreground mt-2 -ml-2.5" onclick={() => (more = !more)}>{more ? "Show less" : "Read more"}</Button>{/if}
	</section>
{/if}

{#if !detail.popular.length && !detail.albums.length}
	<p class="text-muted-foreground mt-6">Nothing from this artist to play yet.</p>
{/if}
