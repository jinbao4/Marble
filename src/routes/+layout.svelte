<script lang="ts">
	import "../app.css";
	import { page } from "$app/state";
	import Shell from "$lib/components/Shell.svelte";

	let { children } = $props();
</script>

{#if page.url.pathname === "/screen"}
	{@render children()}
{:else}
	<Shell>{@render children()}</Shell>
{/if}
