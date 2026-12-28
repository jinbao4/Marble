<script lang="ts">
	import Music from "@lucide/svelte/icons/music";
	import { smallCover } from "$lib/covers";
	import { preferences } from "$lib/preferences.svelte";
	import { cn } from "$lib/utils";

	let { src, alt = "", small = false, class: className }: {
		src?: string | null;
		alt?: string;
		small?: boolean;
		class?: string;
	} = $props();

	let missing = $state<string>();
	const tiny = $derived(src && small && preferences.values.zoom <= 100 ? smallCover(src) : src);
	const shown = $derived(tiny === missing ? src : tiny);
</script>

<span
	class={cn(
		"bg-muted text-muted-foreground relative grid aspect-square shrink-0 place-items-center overflow-hidden rounded-md after:pointer-events-none after:absolute after:inset-0 after:rounded-[inherit] after:inset-ring after:inset-ring-foreground/[0.08]",
		className,
	)}
>
	<Music class="size-1/3 opacity-40" aria-hidden="true" />
	{#key shown}
		{#if shown}
			<img
				src={shown}
				{alt}
				loading="lazy"
				class="absolute inset-0 size-full object-cover opacity-0 transition-opacity duration-300 data-loaded:opacity-100"
				onerror={() => (missing = shown === src ? undefined : shown)}
				onload={(e) => e.currentTarget.setAttribute("data-loaded", "")}
			/>
		{/if}
	{/key}
</span>
