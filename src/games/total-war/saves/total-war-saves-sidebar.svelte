<script lang="ts">
	import { convertFileSrc } from '@tauri-apps/api/core';
	import FileIcon from '@lucide/svelte/icons/file';
	import ShieldIcon from '@lucide/svelte/icons/shield';

	import { diamond } from '@/components/markers.svelte';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import { ProfilesStore, SAVE_FILTERS, SavesStore } from '@/lib/store';
	import { cn } from '@/lib/utils';
	import ProfileList from '@/shell/sidebar/profile-list.svelte';
	import SidebarCount from '@/shell/sidebar/sidebar-count.svelte';
	import SidebarHeading from '@/shell/sidebar/sidebar-heading.svelte';
	import SidebarItem from '@/shell/sidebar/sidebar-item.svelte';

	import {
		TotalWarSavesStore,
		UNREADABLE_CAMPAIGN,
	} from './total-war-saves-store.svelte';

	const profilesStore = ProfilesStore.get();
	const savesStore = SavesStore.get();
	const totalWarSavesStore = TotalWarSavesStore.get();

	const CAMPAIGN =
		'flex h-[46px] w-full cursor-pointer items-center gap-2.5 px-4 text-left hover:bg-hover';
	const ACTIVE = 'bg-fill-2 shadow-[inset_2px_0_0_var(--pink)]';
</script>

<ProfileList />

<div class="flex flex-col pt-1 pb-1.5">
	<SidebarHeading title={t('sidebar.saves.show')} />
	<ul class="flex flex-col gap-px">
		{#each SAVE_FILTERS as filter (filter)}
			<SidebarItem
				isActive={savesStore.filter === filter}
				onclick={() => (savesStore.filter = filter)}
			>
				{@render diamond(savesStore.filter === filter)}
				<span class="min-w-0 flex-1 truncate">
					{t(`saves.filters.${filter}`)}
				</span>
				<SidebarCount value={savesStore.countOf(filter)} />
			</SidebarItem>
		{/each}
	</ul>
</div>

<div class="flex min-h-0 flex-1 flex-col pt-1.5">
	<SidebarHeading title={t('sidebar.saves.campaigns')} />
	<ul class="flex min-h-0 flex-1 flex-col gap-px overflow-y-auto">
		{#each totalWarSavesStore.campaigns as campaign (campaign.id)}
			{@const details = campaign.details}
			{@const isCurrent = totalWarSavesStore.campaignId === campaign.id}
			<li>
				<button
					type="button"
					aria-current={isCurrent}
					class={cn(
						CAMPAIGN,
						isCurrent && ACTIVE,
						campaign.isDimmed && 'opacity-45'
					)}
					onclick={() =>
						totalWarSavesStore.selectCampaign(campaign.id)}
				>
					{#if details?.flag_small}
						<img
							src={convertFileSrc(details.flag_small)}
							alt=""
							width="22"
							height="22"
							class="shrink-0 rounded-[3px]"
						/>
					{:else}
						<span
							class="grid size-[22px] shrink-0 place-items-center rounded-sm bg-fill-1 text-quiet-2"
						>
							<ShieldIcon class="size-3.5" />
						</span>
					{/if}
					<span class="flex min-w-0 flex-col leading-tight">
						<b
							class="truncate text-md font-semibold text-foreground"
						>
							{details?.faction || details?.faction_key}
						</b>
						<span class="text-xs text-detail-soft">
							{t('saves.campaign.summary', {
								turn: details?.turn ?? 0,
								count: campaign.saves.length,
							})}
						</span>
					</span>
				</button>
			</li>
		{:else}
			<li class="px-4 py-2 text-sm text-quiet-2">
				{t('sidebar.saves.noCampaigns')}
			</li>
		{/each}
	</ul>
</div>

{#if totalWarSavesStore.unreadable.length}
	{@const isCurrent = totalWarSavesStore.campaignId === UNREADABLE_CAMPAIGN}
	<div class="flex flex-col pt-1.5 pb-1.5">
		<SidebarHeading title={t('sidebar.saves.notRead')} />
		<ul class="flex flex-col gap-px">
			<li>
				<button
					type="button"
					aria-current={isCurrent}
					class={cn(CAMPAIGN, isCurrent && ACTIVE)}
					onclick={() =>
						totalWarSavesStore.selectCampaign(UNREADABLE_CAMPAIGN)}
				>
					<span
						class="grid size-[22px] shrink-0 place-items-center rounded-sm bg-fill-1 text-quiet-2"
					>
						<FileIcon class="size-3.5" />
					</span>
					<span class="flex min-w-0 flex-col leading-tight">
						<b
							class="truncate text-md font-semibold text-foreground"
						>
							{t('saves.campaign.unreadableSaves')}
						</b>
						<span class="text-xs text-detail-soft">
							{t('saves.campaign.unreadableSummary', {
								count: totalWarSavesStore.unreadable.length,
							})}
						</span>
					</span>
				</button>
			</li>
		</ul>
	</div>
{/if}

<p class="border-t border-line-1 px-4 py-3 text-xs text-quiet-1">
	<Message
		key="sidebar.saves.checkedAgainst"
		values={{ profile: profilesStore.active?.name ?? '' }}
	>
		{#snippet value(text)}
			<b class="font-semibold text-label-soft">{text}</b>
		{/snippet}
	</Message>
</p>
