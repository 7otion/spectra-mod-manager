<script lang="ts">
	import { t } from '@/lib/i18n';
	import {
		LaunchStore,
		LibraryScanStore,
		WorkshopDownloadsStore,
	} from '@/lib/store';

	import AnimatedEllipsis from './animated-ellipsis.svelte';
	import { enrichmentLabel } from './enrichment-label';
	import GameRunning from './game-running.svelte';

	const launchStore = LaunchStore.get();
	const libraryScanStore = LibraryScanStore.get();
	const workshopDownloadsStore = WorkshopDownloadsStore.get();

	const PILL_CLASSES =
		'flex h-6.5 items-center gap-2 self-center rounded-full bg-fill-1 px-3 text-sm font-semibold tabular-nums';

	const scanLabel = $derived.by(() => {
		const enrichment = libraryScanStore.enrichment;
		if (enrichment) return enrichmentLabel(enrichment);
		const progress = libraryScanStore.scanProgress;
		if (!progress?.total) return t('header.scan.starting');
		return t('header.scan.progress', {
			done: progress.done,
			total: progress.total,
		});
	});
	const hasDownloads = $derived(
		workshopDownloadsStore.total > 0 && !workshopDownloadsStore.isOpen
	);
</script>

{#if launchStore.isRunning}
	<GameRunning />
{:else if libraryScanStore.isScanning}
	<span class={PILL_CLASSES}>
		<span class="size-1.5 animate-pulse rounded-full bg-status-update"
		></span>
		{scanLabel}<AnimatedEllipsis />
	</span>
{:else if hasDownloads}
	<button
		type="button"
		class="{PILL_CLASSES} clickable-content cursor-pointer hover:bg-fill-2"
		onclick={() => (workshopDownloadsStore.isOpen = true)}
	>
		<span
			class="size-1.5 rounded-full bg-status-update"
			class:animate-pulse={workshopDownloadsStore.isActive}
		></span>
		{#if workshopDownloadsStore.isActive}
			{t(`header.downloads.progress.${workshopDownloadsStore.kind}`, {
				done: workshopDownloadsStore.done,
				total: workshopDownloadsStore.total,
			})}<AnimatedEllipsis />
		{:else}
			{t(`header.downloads.finished.${workshopDownloadsStore.kind}`, {
				done: workshopDownloadsStore.done,
				total: workshopDownloadsStore.total,
			})}
		{/if}
	</button>
{/if}
