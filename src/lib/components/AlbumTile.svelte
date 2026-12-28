<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import { tile, tileCover } from "$lib/look";
	import type { Album } from "$lib/types";

	/** `by` names the artists, for where albums by different people are mixed. */
	let { album, by = false }: { album: Album; by?: boolean } = $props();
	const facts = $derived(by ? album.artists.map(({ name }) => name).join(", ") : [album.year, album.kind].filter(Boolean).join(" · "));
</script>

<a
	href={`/album?uri=${encodeURIComponent(album.uri)}`}
	class={tile}
>
	<Artwork src={album.image} class="{tileCover} rounded-lg" />
	<span class="min-w-0">
		<span class="block truncate text-sm font-medium">{album.name}</span>
		<span class="text-muted-foreground mt-0.5 block truncate text-xs">{facts}</span>
	</span>
</a>
