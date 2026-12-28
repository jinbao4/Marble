<script lang="ts">
	import DetailHeader from "$lib/components/DetailHeader.svelte";
	import PlayAll from "$lib/components/PlayAll.svelte";
	import TrackRows from "$lib/components/TrackRows.svelte";
	import { songFacts } from "$lib/songFacts";
	import { TrackSet } from "$lib/trackSet.svelte";
	import type { Playlist, Track } from "$lib/types";

	let { detail }: { detail: { playlist: Playlist; tracks: Track[] } } = $props();
	const set = new TrackSet(() => ({ uri: detail.playlist.uri, tracks: detail.tracks }));
</script>

<DetailHeader image={detail.playlist.image} kind="Radio" title={detail.playlist.name}>
	{#if detail.playlist.description}<p class="text-foreground/75 line-clamp-2 text-sm">{detail.playlist.description}</p>{/if}
	<p class="mt-2 text-sm font-medium">{songFacts(detail.tracks).join(" · ")}</p>
</DetailHeader>

{#if detail.tracks.length}
	<PlayAll {set} name={detail.playlist.name} />
	<TrackRows {set} />
{:else}
	<p class="text-muted-foreground mt-6">Spotify has no radio for this yet.</p>
{/if}
