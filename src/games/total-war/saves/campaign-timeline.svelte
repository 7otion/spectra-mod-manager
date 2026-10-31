<script lang="ts">
	import { Slider } from '@/components/ui/slider';

	import { t } from '@/lib/i18n';
	import { cn } from '@/lib/utils';

	import {
		campaignOf,
		TotalWarSavesStore,
	} from './total-war-saves-store.svelte';

	const savesStore = TotalWarSavesStore.get();

	const saves = $derived(savesStore.timeline);
	const lastIndex = $derived(saves.length - 1);
	const selectedIndex = $derived(
		Math.max(
			saves.findIndex((save) => save.id === savesStore.selected?.id),
			0
		)
	);
	const selected = $derived(saves[selectedIndex]);
	const firstTurn = $derived(campaignOf(saves[0])?.turn ?? 0);
	const lastTurn = $derived(campaignOf(saves.at(-1) ?? null)?.turn ?? 0);
</script>

<div class="flex flex-col gap-2">
	<div class="flex items-center gap-3 text-xs">
		<span class="shrink-0 font-mono text-label-soft">T{firstTurn}</span>
		<span class="min-w-0 flex-1 truncate text-center text-foreground-2">
			{t('saves.campaign.tick', {
				turn: campaignOf(selected)?.turn ?? 0,
				name: selected?.details?.save_name ?? selected?.file_name ?? '',
			})}
		</span>
		<span class="shrink-0 font-mono text-label-soft">T{lastTurn}</span>
	</div>
	<div class="relative px-1.5 py-1">
		<Slider
			type="single"
			min={0}
			max={lastIndex}
			step={1}
			value={selectedIndex}
			aria-label={t('saves.campaign.saves')}
			onValueChange={(index: number) => savesStore.select(saves[index])}
		/>
		<div class="pointer-events-none absolute inset-x-1.5 top-1/2">
			{#each saves as save, index (save.id)}
				{#if index !== selectedIndex}
					<span
						class={cn(
							'absolute size-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full',
							save.details?.is_autosave
								? 'bg-quiet-2'
								: 'bg-foreground-2'
						)}
						style:left="{(index / lastIndex) * 100}%"
					></span>
				{/if}
			{/each}
		</div>
	</div>
</div>
