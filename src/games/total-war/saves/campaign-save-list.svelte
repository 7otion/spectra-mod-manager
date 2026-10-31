<script lang="ts">
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';

	import * as ToggleGroup from '@/components/ui/toggle-group';

	import { formatDate, t } from '@/lib/i18n';
	import type { Save } from '@/lib/models';
	import { LaunchStore } from '@/lib/store';
	import { cn } from '@/lib/utils';

	import SaveIssues from './save-issues.svelte';
	import {
		campaignOf,
		TotalWarSavesStore,
		UNREADABLE_CAMPAIGN,
	} from './total-war-saves-store.svelte';

	const launchStore = LaunchStore.get();
	const savesStore = TotalWarSavesStore.get();

	const ROW =
		'grid h-8 w-full cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto_auto] items-center gap-2 rounded-md px-2 text-left text-sm text-foreground-2 hover:bg-fill-1';
	const SEGMENT =
		'h-6 gap-1.5 rounded-md px-[9px] text-xs font-semibold text-quiet-1 data-[state=on]:bg-fill-3 data-[state=on]:text-foreground data-[state=on]:shadow-[0_1px_2px_rgba(0,0,0,0.4)]';

	const isUnreadable = $derived(
		savesStore.campaignId === UNREADABLE_CAMPAIGN
	);
	const namedCount = $derived(
		savesStore.campaignSaves.filter((save) => !save.details?.is_autosave)
			.length
	);

	function runTurns(saves: readonly Save[]): string {
		const turns = saves.map((save) => campaignOf(save)?.turn ?? 0);
		return t('saves.campaign.runTurns', {
			from: Math.min(...turns),
			to: Math.max(...turns),
		});
	}
</script>

<div
	class="flex h-10 shrink-0 items-center gap-2 border-b border-card-div pr-2.5 pl-3.5"
>
	<b class="text-sm font-bold text-label-soft">
		{isUnreadable
			? t('saves.campaign.unreadableSaves')
			: t('saves.campaign.saves')}
	</b>
	<span class="flex-1"></span>
	<ToggleGroup.Root
		type="single"
		spacing={0.5}
		class="gap-0.5 rounded-lg bg-fill-1 p-0.5"
		bind:value={
			() => (savesStore.isNamedOnly ? 'named' : 'all'),
			(value) => (savesStore.isNamedOnly = value === 'named')
		}
	>
		<ToggleGroup.Item value="all" class={SEGMENT}>
			{t('saves.campaign.all')}
			<span class="font-mono text-xs font-normal text-quiet-1">
				{savesStore.campaignSaves.length}
			</span>
		</ToggleGroup.Item>
		<ToggleGroup.Item value="named" class={SEGMENT}>
			{t('saves.campaign.namedOnly')}
			<span class="font-mono text-xs font-normal text-quiet-1">
				{namedCount}
			</span>
		</ToggleGroup.Item>
	</ToggleGroup.Root>
</div>

<ul class="m-0 min-h-0 flex-1 overflow-y-auto p-1.5">
	{#each savesStore.listItems as item (item.kind === 'run' ? item.key : item.save.id)}
		<li>
			{#if item.kind === 'run'}
				<button
					type="button"
					class={ROW}
					onclick={() => savesStore.openRun(item.key)}
				>
					<span class="w-[4ch] font-mono text-xs">
						<ChevronRightIcon class="size-3.5 text-quiet-2" />
					</span>
					<span class="truncate font-medium text-quiet-1">
						{t('saves.campaign.run', { count: item.saves.length })}
					</span>
					<span class="text-xs whitespace-nowrap text-detail-soft">
						{runTurns(item.saves)}
					</span>
					<span></span>
				</button>
			{:else}
				{@const save = item.save}
				{@const campaign = campaignOf(save)}
				{@const isSelected = save.id === savesStore.selected?.id}
				<button
					type="button"
					aria-current={isSelected}
					class={cn(
						ROW,
						isSelected &&
							'bg-fill-2 text-foreground shadow-[inset_2px_0_0_var(--pink)] hover:bg-fill-2'
					)}
					onclick={() => savesStore.select(save)}
					ondblclick={() => launchStore.play({ save })}
				>
					<span class="w-[4ch] font-mono text-xs text-detail-soft">
						{campaign
							? t('saves.campaign.turnShort', {
									turn: campaign.turn,
								})
							: '—'}
					</span>
					<span class="truncate font-semibold text-foreground">
						{save.details?.save_name ?? save.file_name}
					</span>
					<span class="text-xs whitespace-nowrap text-detail-soft">
						{formatDate(save.savedAt, 'dateTime')}
					</span>
					<SaveIssues {save} />
				</button>
			{/if}
		</li>
	{/each}
</ul>
