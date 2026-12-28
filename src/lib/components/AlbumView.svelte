<script lang="ts">
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import DetailHeader from "$lib/components/DetailHeader.svelte";
	import PageActions from "$lib/components/PageActions.svelte";
	import PlayAll from "$lib/components/PlayAll.svelte";
	import TrackRows from "$lib/components/TrackRows.svelte";
	import { songFacts } from "$lib/songFacts";
	import { TrackSet } from "$lib/trackSet.svelte";
	import type { AlbumDetail } from "$lib/types";

	let { detail }: { detail: AlbumDetail } = $props();

	const album = $derived(detail.album);
	const set = new TrackSet(() => ({ uri: detail.album.uri, tracks: detail.tracks }));
	const facts = $derived([album.year, ...songFacts(detail.tracks)].filter(Boolean));
</script>

<DetailHeader image={album.image} kind={album.kind} title={album.name}>
	<p class="text-sm">
		<span class="font-medium"><ArtistLinks track={{ artist: "", artists: album.artists }} /></span>
		<span class="text-foreground/75">{album.artists.length ? " · " : ""}{facts.join(" · ")}</span>
	</p>
</DetailHeader>

{#if detail.tracks.length}
	<PlayAll {set} name={album.name}><PageActions uri={album.uri} name={album.name} item={album} /></PlayAll>
	<TrackRows {set} album />
{:else}
	<p class="text-muted-foreground mt-6">No playable songs on this {album.kind.toLowerCase()}.</p>
{/if}
