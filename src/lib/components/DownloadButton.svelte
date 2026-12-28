<script lang="ts">
	import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
	import CircleCheck from "@lucide/svelte/icons/circle-check";
	import X from "@lucide/svelte/icons/x";
	import { toast } from "svelte-sonner";
	import { errorText } from "$lib/api";
	import IconButton from "$lib/components/IconButton.svelte";
	import { downloads } from "$lib/downloads.svelte";
	import type { Track } from "$lib/types";

	let { episode }: { episode: Track } = $props();
	const done = $derived(downloads.going[episode.uri]);
	const saved = $derived(downloads.has(episode.uri));

	async function press() {
		try {
			if (saved || done !== undefined) await downloads.remove(episode.uri);
			else await downloads.start(episode);
		} catch (error) {
			toast.error(errorText(error));
		}
	}
</script>

<IconButton
	label={done !== undefined ? `Stop downloading ${episode.title}` : saved ? `Delete the download of ${episode.title}` : `Download ${episode.title}`}
	class="group/download relative"
	onclick={press}
>
	{#if done !== undefined}
		<svg viewBox="0 0 24 24" class="text-primary absolute size-6 -rotate-90" aria-hidden="true">
			<circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="2" class="opacity-20" />
			<circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="2" pathLength="1" stroke-dasharray="{Math.max(0.04, done)} 1" />
		</svg>
		<X class="size-3" />
	{:else if saved}<CircleCheck class="text-primary" />
	{:else}<ArrowDownToLine />{/if}
</IconButton>
