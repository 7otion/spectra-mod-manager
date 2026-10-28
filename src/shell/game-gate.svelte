<script lang="ts">
	import type { Snippet } from 'svelte';

	import WordmarkHeader from '@/shell/header/wordmark-header.svelte';

	import GameSelector from '@/pages/game-selector/game-selector.svelte';
	import SchemaSetup from '@/pages/schema-setup/schema-setup.svelte';

	import { GamesStore, SchemasStore } from '@/lib/store';

	let { children }: { children: Snippet } = $props();

	const gamesStore = GamesStore.get();
	const schemasStore = SchemasStore.get();
</script>

{#if !gamesStore.isReady}
	<WordmarkHeader />
{:else if !gamesStore.current || gamesStore.isBrowsing}
	<WordmarkHeader />
	<GameSelector />
{:else if !schemasStore.isReady}
	<WordmarkHeader />
{:else if schemasStore.shouldOffer}
	<WordmarkHeader />
	<SchemaSetup />
{:else}
	{@render children()}
{/if}
