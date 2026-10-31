<script lang="ts">
	import { convertFileSrc } from '@tauri-apps/api/core';
	import ImageOffIcon from '@lucide/svelte/icons/image-off';
	import MapIcon from '@lucide/svelte/icons/map';

	import { t } from '@/lib/i18n';
	import { toUnix } from '@/lib/values';

	import CampaignSaveList from './campaign-save-list.svelte';
	import CampaignTimeline from './campaign-timeline.svelte';
	import SaveCard from './save-card.svelte';
	import SavePanel from './save-panel.svelte';
	import {
		campaignOf,
		TotalWarSavesStore,
	} from './total-war-saves-store.svelte';

	const savesStore = TotalWarSavesStore.get();

	const save = $derived(savesStore.selected);
	const details = $derived(campaignOf(save));
	const mapSource = $derived(
		save && details?.map
			? `${convertFileSrc(details.map)}?v=${save.size_bytes}-${toUnix(save.modified_at)}`
			: null
	);
</script>

<section class="mx-8 mb-5 flex min-h-0 flex-1 gap-4">
	<div class="flex min-h-0 w-[462px] shrink-0 flex-col gap-4">
		<SaveCard class="shrink-0">
			{#if mapSource && details}
				<figure class="relative m-0">
					<img
						src={mapSource}
						alt={t('saves.campaign.map', {
							turn: details.turn,
						})}
						class="block aspect-[5/4] w-full"
					/>
					<figcaption
						class="absolute bottom-2.5 left-2.5 inline-flex h-6 items-center gap-1.5 rounded-full bg-[rgba(8,7,10,0.74)] px-[9px] text-xs text-label-soft"
					>
						<MapIcon class="size-3.5" />
						{t('saves.campaign.map', { turn: details.turn })}
					</figcaption>
				</figure>
			{:else}
				<div
					class="flex aspect-[5/4] w-full flex-col items-center justify-center gap-2 bg-[repeating-linear-gradient(135deg,rgba(255,255,255,0.02)_0_10px,transparent_10px_20px),var(--bg-2)] text-center text-sm text-quiet-2"
				>
					<ImageOffIcon class="size-4" />
					<b class="text-md text-foreground-2">
						{t('saves.campaign.noMap')}
					</b>
					<span class="max-w-72">{t('saves.campaign.noMapHint')}</span
					>
				</div>
			{/if}

			{#if savesStore.campaign && savesStore.timeline.length > 1}
				<div class="p-2.5">
					<CampaignTimeline />
				</div>
			{/if}
		</SaveCard>

		<SaveCard class="flex-1">
			<CampaignSaveList />
		</SaveCard>
	</div>

	{#if save}
		<SavePanel {save} />
	{/if}
</section>
