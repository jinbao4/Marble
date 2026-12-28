<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import { tile, tileCover } from "$lib/look";
	import type { Playlist } from "$lib/types";

	let { playlist, subtitle }: { playlist: Playlist; subtitle?: string } = $props();
</script>

<a
	href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`}
	class={tile}
>
	<Artwork src={playlist.image} class="{tileCover} rounded-lg" />
	<span class="min-w-0">
		<span class="block truncate text-sm font-medium">{playlist.name}</span>
		{#if subtitle}<span class="text-muted-foreground mt-0.5 block truncate text-xs">{subtitle}</span>{/if}
	</span>
</a>
