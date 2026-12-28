<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import type { Playlist } from "$lib/types";

	let { playlist }: { playlist: Playlist } = $props();
</script>

<a
	href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`}
	title={playlist.name}
	aria-label={playlist.name}
	class="focus-visible:ring-ring/50 block rounded-lg transition-[filter] duration-200 outline-none hover:brightness-110 focus-visible:ring-3"
>
	<Artwork src={playlist.image} class="w-full rounded-lg shadow-lg shadow-black/20" />
</a>
