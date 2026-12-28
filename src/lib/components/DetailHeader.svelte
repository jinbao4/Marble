<script module lang="ts">
	/** How big the picture is. A short window gets a small one, so the songs start sooner. Loading pages use it too. */
	export const PICTURE = "size-20 @sm:size-28 @lg:size-36 @3xl:size-48 [@media(max-height:44rem)]:size-20 [@media(max-height:44rem)]:@sm:size-24";
</script>

<script lang="ts">
	import type { Snippet } from "svelte";
	import Artwork from "$lib/components/Artwork.svelte";

	let { image, kind, title, round = false, children }: {
		image: string | null;
		kind: string;
		title: string;
		round?: boolean;
		children?: Snippet;
	} = $props();
</script>

<header class="relative -mx-6 -mt-6 flex items-end gap-4 overflow-hidden p-6 @lg:gap-5 @lg:pt-12 [@media(max-height:44rem)]:pt-6">
	{#if image}
		<img class="absolute inset-0 size-full scale-125 object-cover opacity-45 blur-3xl" src={image} alt="" />
	{/if}
	<div class="from-background to-background/20 absolute inset-0 bg-gradient-to-t"></div>
	<Artwork src={image} class="{PICTURE} shadow-2xl {round ? 'rounded-full' : 'rounded-lg'}" />
	<div class="relative min-w-0 flex-1">
		<p class="text-xs font-medium">{kind}</p>
		<h1 {title} class="my-1 line-clamp-4 pb-1 text-xl font-bold tracking-tight wrap-anywhere @sm:text-2xl @lg:my-2 @lg:line-clamp-3 @lg:text-4xl @3xl:text-5xl [@media(max-height:44rem)]:my-1 [@media(max-height:44rem)]:@lg:text-3xl">{title}</h1>
		{@render children?.()}
	</div>
</header>
