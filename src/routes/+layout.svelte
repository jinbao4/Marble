<script lang="ts">
	import "../app.css";
	import { page } from "$app/state";
	import Shell from "$lib/components/Shell.svelte";

	let { children } = $props();
</script>

<!-- The lyrics window has no player, library or bars of its own. -->
{#if page.url.pathname === "/screen"}
	{@render children()}
{:else}
	<Shell>{@render children()}</Shell>
{/if}
