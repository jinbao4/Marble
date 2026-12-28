<script lang="ts">
	import AlbumTile from "$lib/components/AlbumTile.svelte";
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
</script>

<DetailHeader image={detail.artist.image} kind="Artist" title={detail.artist.name} round>
	{#if detail.monthlyListeners !== null}
		<p class="text-sm font-medium">{detail.monthlyListeners.toLocaleString()} monthly listeners</p>
	{/if}
</DetailHeader>

{#if detail.popular.length}
	<PlayAll {set} name={detail.artist.name}><PageActions uri={detail.artist.uri} name={detail.artist.name} /></PlayAll>
	<h2 class="mb-3 text-xl font-semibold tracking-tight">Popular</h2>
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
			<h2 class="mb-1 text-xl font-semibold tracking-tight">{title}</h2>
			<div class="-mx-3 grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] @3xl:grid-cols-[repeat(auto-fill,minmax(10rem,1fr))]">
				{#each albums as album (album.uri)}<AlbumTile {album} />{/each}
			</div>
		</section>
	{/if}
{/each}

{#if !detail.popular.length && !detail.albums.length}
	<p class="text-muted-foreground mt-6">Nothing from this artist to play yet.</p>
{/if}
