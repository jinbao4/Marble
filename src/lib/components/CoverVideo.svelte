<script module lang="ts">
	import { remember } from "$lib/remember";

	const recent = remember<string | null>(20);
</script>

<script lang="ts">
	import { coverVideo } from "$lib/api";
	import { attention } from "$lib/attention.svelte";
	import Cover from "$lib/components/Cover.svelte";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";
	import { ready } from "$lib/ready";
	import { cn } from "$lib/utils";

	/** `showing` tells the page around it whether a video has taken the cover's place. */
	let { class: className, videoClass, showing = $bindable(false) }: { class?: string; videoClass?: string; showing?: boolean } = $props();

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
			recent(song, () => coverVideo(song)).then((src) => { if (current && src) video = { uri: song, src }; }, () => { /* The cover is fine. */ });
		}, 600);
		return () => {
			current = false;
			clearTimeout(wait);
		};
	});
	$effect(() => { showing = !!video && shown; });
	$effect(() => {
		if (!element) return;
		if (moving) void element.play().catch(() => {});
		else element.pause();
	});
</script>

<!-- The cover stays until the video can really play, so nothing half-loaded shows. -->
{#if !video || !shown}<Cover src={player.now?.track.artwork} class={className} />{/if}
{#if video}
	<div class={cn("relative overflow-hidden bg-black", className, videoClass, !shown && "pointer-events-none absolute size-px opacity-0")}>
		<video
			bind:this={element}
			src={video.src}
			loop
			muted
			playsinline
			aria-hidden="true"
			onloadeddata={() => (shown = true)}
			onerror={() => (video = null)}
			class="absolute inset-0 size-full object-cover"
		></video>
	</div>
{/if}
