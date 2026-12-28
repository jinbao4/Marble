<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import { tile, tileCover } from "$lib/look";
	import type { Artist } from "$lib/types";

	let { artist }: { artist: Artist } = $props();
</script>

<a
	href={`/artist?uri=${encodeURIComponent(artist.uri)}`}
	class={tile}
>
	<Artwork src={artist.image} class="{tileCover} rounded-full" />
	<span class="block truncate text-center text-sm font-medium">{artist.name}</span>
</a>
