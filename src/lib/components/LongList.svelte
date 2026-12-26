<script lang="ts" generics="T">
	import type { Snippet } from "svelte";
	import { rowsInView } from "$lib/rows";

	/** A list that only builds the rows near the screen, so a huge playlist costs no more than a short one. */
	let { items, height, row }: {
		items: T[];
		/** Every row's height in pixels. */
		height: number;
		row: Snippet<[T, number]>;
	} = $props();

	let list = $state<HTMLElement>();
	let top = $state(0);
	let view = $state(800);
	const range = $derived(rowsInView(top, view, height, items.length));
	const first = $derived(range.first);
	const last = $derived(range.last);

	$effect(() => {
		if (!list) return;
		const start = list;
		// The page scrolls inside an element, not the window.
		let parent = start.parentElement;
		while (parent && !/auto|scroll/.test(getComputedStyle(parent).overflowY)) parent = parent.parentElement;
		const root = parent ?? document.documentElement;
		const look = () => {
			top = root.getBoundingClientRect().top - start.getBoundingClientRect().top;
			view = root.clientHeight;
		};
		const resized = new ResizeObserver(look);
		resized.observe(root);
		root.addEventListener("scroll", look, { passive: true });
		return () => {
			resized.disconnect();
			root.removeEventListener("scroll", look);
		};
	});
</script>

<ol bind:this={list}>
	<li aria-hidden="true" style:height="{first * height}px"></li>
	{#each items.slice(first, last) as item, n (first + n)}{@render row(item, first + n)}{/each}
	<li aria-hidden="true" style:height="{(items.length - last) * height}px"></li>
</ol>
