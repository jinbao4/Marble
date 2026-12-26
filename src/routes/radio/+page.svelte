<script lang="ts">
	import { page } from "$app/state";
	import { radio } from "$lib/api";
	import DetailPage from "$lib/components/DetailPage.svelte";
	import RadioView from "$lib/components/RadioView.svelte";

	const uri = $derived(page.url.searchParams.get("uri") ?? "");
	// Artists and songs have their own pages under the same address, so this one is kept apart.
	const load = (key: string) => radio(key.replace(/^radio /, ""));
</script>

<DetailPage uri={`radio ${uri}`} name="radio" {load}>
	{#snippet children(detail)}<RadioView {detail} />{/snippet}
</DetailPage>
