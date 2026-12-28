<script lang="ts">
	import QueueActions from "$lib/components/QueueActions.svelte";
	import Play from "@lucide/svelte/icons/play";
	import { prepareTrack } from "$lib/actions";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import { card } from "$lib/look";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	let { track, onclick }: { track: Track; onclick: () => void } = $props();
	const active = $derived(player.now?.track.uri === track.uri);
</script>

<div data-card class="group/card flex min-w-0 items-center rounded-lg pr-1 {card}">
<!-- The button covers the card. The names sit on top of it, so they can be links. -->
<div class="group relative flex min-w-0 flex-1 items-center gap-3 overflow-hidden rounded-lg">
	<button
		class="focus-visible:ring-ring/50 absolute inset-0 rounded-lg outline-none focus-visible:ring-3 focus-visible:ring-inset"
		aria-label={`Play ${track.title} by ${track.artist}${track.explicit ? ", explicit" : ""}`}
		{@attach prepareTrack(track)}
		{onclick}
	></button>
	<Artwork src={track.artwork} class="pointer-events-none size-14 rounded-none" />
	<span class="pointer-events-none relative min-w-0 flex-1">
		<span class="block truncate text-sm font-medium {active ? 'text-primary' : ''}">{track.title}</span>
		<span class="text-muted-foreground block truncate text-xs"><SongBadges {track} /><ArtistLinks {track} /></span>
	</span>
	<Play class="pointer-events-none hidden size-4 shrink-0 fill-current group-hover:block group-focus-within:block" aria-hidden="true" />
</div>
<QueueActions {track} class="opacity-0 group-focus-within/card:opacity-100 group-hover/card:opacity-100 data-[state=open]:opacity-100" />
</div>
