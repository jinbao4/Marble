<script lang="ts">
	import { coverVideo } from "$lib/api";
	import { attention } from "$lib/attention.svelte";
	import Cover from "$lib/components/Cover.svelte";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";
	import { ready } from "$lib/ready";
	import { cn } from "$lib/utils";

	/** The playing song's looping video, when it has one. Otherwise its cover. */
	let { class: className, videoClass }: { class?: string; videoClass?: string } = $props();

	const uri = $derived(player.now?.track.uri);
	const wanted = $derived(ready("coverVideo") && preferences.values.coverVideo && uri?.startsWith("spotify:track:") ? uri : null);
	const moving = $derived(!!player.now?.playing && !attention.resting);
	let video = $state<{ uri: string; src: string } | null>(null);
	let element = $state<HTMLVideoElement>();
	let shown = $state(false);

	$effect(() => {
		video = null;
		shown = false;
		if (!wanted) return;
		const song = wanted;
		let current = true;
		// Skipping through songs shouldn't ask for every video.
		const wait = setTimeout(() => {
			coverVideo(song).then((src) => { if (current && src) video = { uri: song, src }; }, () => { /* The cover is fine. */ });
		}, 600);
		return () => {
			current = false;
			clearTimeout(wait);
		};
	});
	$effect(() => {
		if (!element) return;
		if (moving) void element.play().catch(() => {});
		else element.pause();
	});
</script>

{#if video}
	<div class={cn("relative overflow-hidden bg-black", className, videoClass)}>
		{#if !shown}<Cover src={player.now?.track.artwork} class="absolute inset-0 size-full object-cover" />{/if}
		<video
			bind:this={element}
			src={video.src}
			loop
			muted
			playsinline
			aria-hidden="true"
			onloadeddata={() => (shown = true)}
			onerror={() => (video = null)}
			class="absolute inset-0 size-full object-cover transition-opacity duration-500 {shown ? '' : 'opacity-0'}"
		></video>
	</div>
{:else}
	<Cover src={player.now?.track.artwork} class={className} />
{/if}
