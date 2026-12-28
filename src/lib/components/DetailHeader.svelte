<script module lang="ts">
	/** How big the picture is. A short window gets a small one, so the songs start sooner. Loading pages use it too. */
	export const PICTURE = "size-20 @sm:size-28 @lg:size-36 @3xl:size-48 short:size-20 short:@sm:size-24";
	/** The room a banner gets above the picture, inside a page that already has a margin. */
	export const UNDER_BANNER = "pt-16 @lg:pt-24 @3xl:pt-28 short:pt-10";
</script>

<script lang="ts">
	import type { Snippet } from "svelte";
	import Artwork from "$lib/components/Artwork.svelte";

	let { image, banner = null, kind, title, round = false, children }: {
		image: string | null;
		/** A wide picture behind the name. It fades into the page. */
		banner?: string | null;
		kind: string;
		title: string;
		round?: boolean;
		children?: Snippet;
	} = $props();
</script>

<header class="relative -mx-6 -mt-6 px-6 pt-6 pb-2">
	{#if image}
		<!-- The cover's colours run on behind the buttons and first songs, and fade out before they get in the way. -->
		<div aria-hidden="true" class="pointer-events-none absolute inset-x-0 top-0 -z-10 h-[32rem] overflow-hidden short:h-80 [mask-image:linear-gradient(#000,#000c_30%,#0006_60%,#0002_82%,#0000)]">
			<img class="size-full scale-150 object-cover {banner ? 'opacity-[calc(var(--ambience-opacity)*0.45)]' : 'opacity-[calc(var(--ambience-opacity)*0.78)]'} brightness-(--ambience-brightness) blur-3xl saturate-150" src={image} alt="" />
		</div>
	{/if}
	{#if banner}
		<!-- Mostly gone by the time it reaches the name, so any photo leaves it readable. -->
		<img src={banner} alt="" class="pointer-events-none absolute inset-0 -z-10 size-full object-cover object-[50%_25%] [mask-image:linear-gradient(#000_25%,#0009_45%,#0004_58%,#0001_75%,#0000)]" />
	{/if}
	<div class="flex items-end gap-4 @lg:gap-6 {banner ? UNDER_BANNER : '@lg:pt-6 short:pt-0'}">
		<Artwork src={image} class="{PICTURE} shadow-2xl shadow-black/40 {round ? 'rounded-full' : 'rounded-xl'}" />
		<div class="relative min-w-0 flex-1 {banner ? '[filter:drop-shadow(0_0_0.75rem_var(--background))]' : ''}">
			{#if !banner}<p class="text-foreground/80 text-sm font-medium">{kind}</p>{/if}
			<h1 {title} class="my-1 {banner ? 'line-clamp-2' : 'line-clamp-4 @lg:line-clamp-3'} pb-1 text-xl font-extrabold tracking-tight wrap-anywhere @sm:text-2xl @lg:my-2 @lg:text-4xl {title.length <= 22 ? '@3xl:text-6xl' : '@3xl:text-5xl'} short:my-1 short:@lg:text-3xl">{title}</h1>
			{@render children?.()}
		</div>
	</div>
</header>
