<script lang="ts">
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import { playTrack, prepareTrack } from "$lib/actions";
	import { blocks } from "$lib/blocks.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import LikeButton from "$lib/components/LikeButton.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import { card } from "$lib/look";
	import { player } from "$lib/player.svelte";
	import { songMenu } from "$lib/rightClick";
	import type { Artist, Track } from "$lib/types";

	/** The best match of a search, large. A song plays, an artist opens. */
	let { result }: { result: Track | Artist } = $props();
	const track = $derived("title" in result ? result : null);
	const image = $derived("title" in result ? result.artwork : result.image);
	const name = $derived("title" in result ? result.title : result.name);
	const current = $derived(!!track && player.now?.track.uri === track.uri);
	const playing = $derived(current && !!player.now?.playing);
	const cover = "absolute inset-0 rounded-2xl outline-none focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset";
</script>

<div data-card class="group relative isolate flex items-center gap-4 overflow-hidden rounded-2xl p-4 @3xl:h-60 @3xl:flex-col @3xl:items-start @3xl:justify-between @3xl:p-5 {card} {track && blocks.has(track) ? 'opacity-45' : ''}" {@attach track && songMenu(() => ({ track }))}>
	{#if image}<img src={image} alt="" class="absolute inset-0 -z-10 size-full scale-150 object-cover opacity-[calc(var(--ambience-opacity)*0.6)] brightness-(--ambience-brightness) blur-3xl saturate-150" />{/if}
	{#if track}
		<button class={cover} aria-label={`${playing ? "Pause" : "Play"} ${track.title} by ${track.artist}${track.explicit ? ", explicit" : ""}`}
			{@attach prepareTrack(current ? undefined : track)}
			onclick={() => (current ? player.send({ action: "toggle" }) : playTrack(track))}></button>
	{:else}
		<a class={cover} href={`/artist?uri=${encodeURIComponent(result.uri)}`} aria-label={name}></a>
	{/if}
	<Artwork src={image} class="pointer-events-none size-20 shadow-xl shadow-black/30 @3xl:size-28 {track ? 'rounded-xl' : 'rounded-full'}" />
	<div class="pointer-events-none flex w-full min-w-0 items-end gap-3">
		<div class="min-w-0 flex-1">
			<p class="line-clamp-2 text-xl leading-tight font-bold tracking-tight wrap-anywhere @3xl:text-2xl {current ? 'text-primary' : ''}">{name}</p>
			<p class="text-foreground/80 mt-1 truncate text-sm">{#if track}<SongBadges {track} />Song · <ArtistLinks {track} />{:else}Artist{/if}</p>
		</div>
		{#if track}
			<span class="pointer-events-auto relative"><LikeButton {track} /></span>
			<span aria-hidden="true" class="bg-primary text-primary-foreground grid size-11 shrink-0 place-items-center rounded-xl shadow-lg shadow-black/25">
				{#if playing}<Pause class="size-5 fill-current" />{:else}<Play class="size-5 translate-x-px fill-current" />{/if}
			</span>
		{/if}
	</div>
</div>
