<script lang="ts">
	import FolderIcon from '@lucide/svelte/icons/folder';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import SaveIcon from '@lucide/svelte/icons/save';

	import ModDetailsPanel from '@/components/mod-details/mod-details-panel.svelte';
	import PageHeader from '@/components/page-header.svelte';
	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import { ModTable } from '@/lib/mod-table/mod-table-state.svelte';
	import { GamesStore, ProfilesStore, SavesStore } from '@/lib/store';

	import CampaignStage from './campaign-stage.svelte';
	import SavesFilterBar from './saves-filter-bar.svelte';
	import { TotalWarSavesStore } from './total-war-saves-store.svelte';

	const gamesStore = GamesStore.get();
	const profilesStore = ProfilesStore.get();
	const savesStore = SavesStore.get();
	const totalWarSavesStore = TotalWarSavesStore.get();

	const ARROW_WIDGETS =
		'[role="menu"],[role="listbox"],[role="slider"],[role="tablist"]';

	let searchInput = $state<HTMLInputElement | null>(null);

	const profileName = $derived(profilesStore.active?.name ?? '');

	function isInWidget(target: EventTarget | null): boolean {
		return (
			target instanceof Element && target.closest(ARROW_WIDGETS) !== null
		);
	}

	function onkeydown(event: KeyboardEvent): void {
		if (event.defaultPrevented || ModTable.isInDialog(event.target)) return;
		if (event.ctrlKey && event.key.toLowerCase() === 'f') {
			event.preventDefault();
			searchInput?.focus();
			return;
		}
		if (ModTable.isTyping(event.target)) return;
		if (event.key === 'Escape' && savesStore.detailsMod) {
			event.preventDefault();
			savesStore.closeDetails();
			return;
		}
		if (
			(event.key === 'ArrowLeft' || event.key === 'ArrowRight') &&
			!savesStore.detailsMod &&
			!isInWidget(event.target)
		) {
			event.preventDefault();
			totalWarSavesStore.step(event.key === 'ArrowLeft' ? -1 : 1);
		}
	}
</script>

<svelte:window {onkeydown} />

{#snippet bold(text: string)}
	<b class="font-bold text-foreground-2">{text}</b>
{/snippet}

<div class="relative flex min-h-0 flex-1 flex-col bg-page">
	<PageHeader title={t('saves.title')}>
		<p class="flex items-center gap-4 text-lg font-medium text-detail-soft">
			<span>
				<Message
					key="saves.stats.count"
					values={{ count: savesStore.list.length }}
				>
					{#snippet value(text)}
						{@render bold(text)}
					{/snippet}
				</Message>
			</span>
			<span>·</span>
			<span>
				<Message
					key="saves.stats.campaigns"
					values={{ count: totalWarSavesStore.campaigns.length }}
				>
					{#snippet value(text)}
						{@render bold(text)}
					{/snippet}
				</Message>
			</span>
			<span>·</span>
			<span>
				<Message
					key="saves.stats.against"
					values={{ profile: profileName }}
				>
					{#snippet value(text)}
						{@render bold(text)}
					{/snippet}
				</Message>
			</span>
		</p>

		{#snippet toolbar()}
			<SavesFilterBar bind:searchInput />
		{/snippet}
	</PageHeader>

	{#if savesStore.list.length}
		<CampaignStage />
	{:else if savesStore.isLoaded}
		<section
			class="mx-8 mb-8 flex flex-1 flex-col items-center justify-center gap-2.5 rounded-xl bg-tone-1 text-center"
		>
			<span
				class="grid size-18 place-items-center rounded-full bg-fill-1 text-quiet-1"
			>
				<SaveIcon class="size-6" />
			</span>
			<h2 class="mt-1.5 font-blackletter text-[38px] font-medium">
				{t('saves.empty.title')}
			</h2>
			<p class="max-w-[440px] text-md leading-relaxed text-quiet-1">
				{t('saves.empty.description', {
					game: gamesStore.current?.title ?? '',
					profile: profileName,
				})}
			</p>
			<div class="mt-2 flex gap-2">
				<Button
					variant="secondary"
					onclick={() => savesStore.openFolder()}
				>
					<FolderIcon />
					{t('header.saves.openFolder')}
				</Button>
				<Button variant="ghost" onclick={() => savesStore.rescan()}>
					<RefreshCwIcon />
					{t('header.saves.rescan')}
				</Button>
			</div>
		</section>
	{/if}

	{#if savesStore.detailsMod}
		<ModDetailsPanel
			mod={savesStore.detailsMod}
			onopen={(mod) => savesStore.openDetails(mod)}
			onclose={() => savesStore.closeDetails()}
		/>
	{/if}
</div>
