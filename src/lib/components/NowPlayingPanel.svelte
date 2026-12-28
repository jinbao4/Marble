<script lang="ts">
	import QueueActions from "$lib/components/QueueActions.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import X from "@lucide/svelte/icons/x";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import CoverVideo from "$lib/components/CoverVideo.svelte";
	import Lyrics from "$lib/components/Lyrics.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { dj } from "$lib/dj.svelte";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { ui } from "$lib/ui.svelte";

	const track = $derived(player.now?.track);
	const playlist = $derived(
		[...spotifyData.library, ...spotifyData.dailyMixes].find((p) => p.uri === player.playlistUri),
	);
	let video = $state(false);
	// Only a video fades into the panel. A still cover often has words on it, so it keeps its own box.
	const fade = $derived(video && preferences.values.fadeVideo);
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 pb-4">
	<!-- Sits on a faded video and scrolls away with it. The shade keeps the name readable on bright ones. -->
	<div class="relative z-10 -mx-4 flex h-14 short:h-12 shrink-0 items-center justify-between pr-2 pl-4 {fade ? 'from-background/70 bg-gradient-to-b to-transparent' : ''}">
		<p class="truncate text-sm font-semibold">{dj.block ? `DJ · ${dj.block.name}` : (playlist?.name ?? "Now playing")}</p>
		<IconButton label="Close" onclick={() => ui.toggleNowPlaying()}><X /></IconButton>
	</div>

	{#if track}
		<!-- The artwork leaves room for the song's name under it. A video keeps the full width and is cut shorter. -->
		<div class={video ? "contents" : "mx-auto w-full max-w-[max(6rem,100dvh-20rem)] shrink-0"}>
			<CoverVideo
				bind:showing={video}
				class="rounded-xl shadow-xl shadow-black/30"
				videoClass="aspect-[3/4] max-h-[max(10rem,100dvh-22rem)] shrink-0 {fade ? '-mx-4 -mt-14 short:-mt-12 -mb-8 rounded-none bg-transparent [mask-repeat:no-repeat] [mask-image:linear-gradient(#000_50%,#000b_70%,#0005_85%,#0000)]' : 'w-full'}"
			/>
		</div>

		<div class="relative mt-4">
			<div class="flex items-center justify-between gap-2">
				<p class="min-w-0 text-xl leading-tight font-bold tracking-tight wrap-anywhere">{track.title}</p>
				<QueueActions {track} />
			</div>
			<p class="text-muted-foreground mt-1"><SongBadges {track} /><ArtistLinks {track} /></p>
		</div>

		{#if !track.uri.startsWith("spotify:episode:")}
			{#if page.url.pathname !== "/lyrics"}
				<div data-card class="bg-foreground/[0.07] mt-5 rounded-xl p-4">
					<p class="mb-3 text-sm font-semibold">Lyrics</p>
					<Lyrics class="max-h-72 text-xl" />
				</div>
			{/if}
			<button
				class="text-foreground/40 hover:text-foreground/80 focus-visible:text-foreground mx-auto mt-auto pt-6 text-xs transition-colors duration-200 outline-none focus-visible:underline"
				onclick={() => {
					if (!track) return;
					ui.podcastSearch = false;
					ui.query = [track.title, track.artist.split(", ")[0]].join(" ").trim();
					void goto("/search");
				}}>Find other versions</button
			>
		{/if}
	{:else}
		<p class="text-muted-foreground mt-10 text-center text-sm">Nothing playing.</p>
	{/if}
</div>
