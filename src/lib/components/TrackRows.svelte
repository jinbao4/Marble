<script lang="ts">
	import LikeButton from "$lib/components/LikeButton.svelte";
	import Clock3 from "@lucide/svelte/icons/clock-3";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import Volume2 from "@lucide/svelte/icons/volume-2";
	import { prepareTrack } from "$lib/actions";
	import AlbumLink from "$lib/components/AlbumLink.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import { blocks } from "$lib/blocks.svelte";
	import { songMenu } from "$lib/rightClick";
	import { formatTime } from "$lib/lrc";
	import type { TrackSet } from "$lib/trackSet.svelte";

	/** `album` is for an album's own songs: no covers, and the artists under each title. */
	let { set, limit = Infinity, album = false }: { set: TrackSet; limit?: number; album?: boolean } = $props();
</script>

{#if album}
	<div class="text-muted-foreground mb-2 flex items-center gap-3 border-b px-2 pb-2 text-sm">
		<span class="w-6 text-center">#</span><span class="flex-1">Title</span>
		<span class="hidden w-10 @xs:block"><Clock3 class="ml-auto size-4" aria-label="Duration" /></span><span class="w-8"></span>
	</div>
{/if}
<ol>
	{#each set.tracks.slice(0, limit) as track, i (i)}
		<!-- The button covers the row. The names sit on top of it, so they can be links. -->
		<li {@attach songMenu(() => ({ track }))} class="group hover:bg-accent focus-within:bg-accent relative flex items-center gap-3 rounded-lg p-2 text-sm transition-colors duration-200 {blocks.has(track) ? 'opacity-45' : ''}">
			<button
				class="focus-visible:ring-ring/50 absolute inset-0 rounded-lg outline-none focus-visible:ring-3"
				aria-current={set.selected === i ? "true" : undefined}
				aria-label="{set.selected === i && set.playing ? 'Pause' : 'Play'} {track.title} by {track.artist}{track.explicit ? ', explicit' : ''}"
				{@attach prepareTrack(set.selected === i ? undefined : track)}
				onclick={() => set.select(i)}
			></button>
			<span class="text-muted-foreground pointer-events-none relative w-6 shrink-0 place-items-center tabular-nums group-hover:hidden {album ? 'grid' : 'hidden @sm:grid'}">
				{#if set.selected === i && set.playing}<Volume2 class="text-primary size-4" />{:else}{i + 1}{/if}
			</span>
			<span class="pointer-events-none relative hidden w-6 shrink-0 place-items-center {album ? 'group-hover:grid' : '@sm:group-hover:grid'}">
				{#if set.selected === i && set.playing}<Pause class="size-4" />{:else}<Play class="size-4" />{/if}
			</span>
			{#if !album}<Artwork small src={track.artwork} class="pointer-events-none size-10" />{/if}
			<span class="pointer-events-none relative min-w-0 flex-1">
				<span class="block truncate font-medium {set.selected === i ? 'text-primary' : ''}">{track.title}</span>
				<span class="text-muted-foreground block truncate">
					<SongBadges {track} /><ArtistLinks {track} />
				</span>
			</span>
			{#if !album}
				<span class="text-muted-foreground pointer-events-none relative hidden w-1/4 truncate @xl:block @3xl:w-1/3">
					<AlbumLink {track} text={track.album} />
				</span>
			{/if}
			<span class="text-muted-foreground pointer-events-none relative hidden w-10 shrink-0 text-right tabular-nums @xs:block">{formatTime(track.durationMs)}</span>
			<LikeButton {track} />
		</li>
	{/each}
</ol>
