<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';

	import ColorDialog from '@/components/color-dialog.svelte';
	import { diamond } from '@/components/markers.svelte';

	import { t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import type { Tag, TagColor } from '@/lib/models';
	import {
		GamesStore,
		LibraryFilterStore,
		librarySourcesOf,
		MOD_STATES,
		TagsStore,
		type LibrarySource,
		type ModState,
	} from '@/lib/store';

	import DeleteTagDialog from './delete-tag-dialog.svelte';
	import ManageTagsDialog from './manage-tags-dialog.svelte';
	import SidebarCount from './sidebar-count.svelte';
	import SidebarDivider from './sidebar-divider.svelte';
	import SidebarHeadingAction from './sidebar-heading-action.svelte';
	import SidebarHeading from './sidebar-heading.svelte';
	import SidebarItem from './sidebar-item.svelte';
	import TagFacet from './tag-facet.svelte';

	const SOURCE_NAMES: Record<LibrarySource, MessageKey> = {
		steam: 'sidebar.library.sources.steam',
		nexus: 'sidebar.library.sources.nexus',
		manual: 'sidebar.library.sources.manual',
	};

	const STATE_NAMES: Record<ModState, MessageKey> = {
		'in-no-profile': 'sidebar.library.states.inNoProfile',
		'has-notices': 'sidebar.library.states.hasNotices',
	};

	const DOWNLOADING_COUNT = 1;

	const gamesStore = GamesStore.get();
	const libraryFilterStore = LibraryFilterStore.get();
	const tagsStore = TagsStore.get();

	let isManagingTags = $state(false);
	let deleting = $state<Tag | null>(null);
	let recoloring = $state.raw<Tag | null>(null);

	async function recolor(color: TagColor): Promise<void> {
		const tag = recoloring!;
		if (color !== (tag.color ?? 'ash')) await tagsStore.recolor(tag, color);
	}
</script>

{#snippet stateItem(state: ModState)}
	{@const isPressed = libraryFilterStore.states.includes(state)}
	<SidebarItem
		isActive={isPressed}
		onclick={() => libraryFilterStore.toggleState(state)}
	>
		{@render diamond(isPressed)}
		<span class="min-w-0 flex-1 truncate">
			{t(STATE_NAMES[state])}
		</span>
		<SidebarCount value={libraryFilterStore.stateCounts[state]} />
	</SidebarItem>
{/snippet}

<div class="flex flex-col pt-4 pb-1.5">
	<SidebarHeading title={t('sidebar.library.source')}>
		{#if libraryFilterStore.sources.length}
			<SidebarHeadingAction
				onclick={() => libraryFilterStore.clearSources()}
			>
				{t('common.clear')}
			</SidebarHeadingAction>
		{/if}
	</SidebarHeading>
	<ul class="flex flex-col gap-px">
		{#each librarySourcesOf(gamesStore.current) as source (source)}
			{@const isPressed = libraryFilterStore.sources.includes(source)}
			<SidebarItem
				isActive={isPressed}
				onclick={() => libraryFilterStore.toggleSource(source)}
			>
				{@render diamond(isPressed)}
				<span class="min-w-0 flex-1 truncate"
					>{t(SOURCE_NAMES[source])}</span
				>
				<SidebarCount value={libraryFilterStore.sourceCounts[source]} />
			</SidebarItem>
		{/each}
	</ul>
</div>
<SidebarDivider />
<div class="flex flex-col pt-4 pb-1.5">
	<SidebarHeading title={t('sidebar.library.state')}>
		{#if libraryFilterStore.states.length}
			<SidebarHeadingAction
				onclick={() => libraryFilterStore.clearStates()}
			>
				{t('common.clear')}
			</SidebarHeadingAction>
		{/if}
	</SidebarHeading>
	<ul class="flex flex-col gap-px">
		{#each MOD_STATES as state (state)}
			{@render stateItem(state)}
			{#if state === 'has-notices'}
				<SidebarItem>
					{@render diamond(false)}
					<span class="min-w-0 flex-1 truncate">
						{t('sidebar.library.states.downloading')}
					</span>
					<SidebarCount value={DOWNLOADING_COUNT} />
				</SidebarItem>
			{/if}
		{/each}
	</ul>
</div>
<SidebarDivider />
<div class="flex min-h-0 flex-1 flex-col pt-4 pb-1.5">
	<SidebarHeading title={t('sidebar.library.tags')}>
		{#if libraryFilterStore.tagIds.length}
			<SidebarHeadingAction
				onclick={() => libraryFilterStore.clearTags()}
			>
				{t('common.clear')}
			</SidebarHeadingAction>
		{/if}
		<SidebarHeadingAction
			tooltip={t('sidebar.library.newTagTooltip')}
			onclick={() => (isManagingTags = true)}
		>
			<PlusIcon class="size-3.5" />
			{t('common.new')}
		</SidebarHeadingAction>
	</SidebarHeading>
	<div class="min-h-0 flex-1 overflow-y-auto">
		<ul class="flex flex-col gap-px">
			{#each tagsStore.list as tag (tag.id)}
				<TagFacet
					{tag}
					ondelete={() => (deleting = tag)}
					onpickcolor={() => (recoloring = tag)}
				/>
			{:else}
				<li class="px-4 text-sm text-muted-foreground">
					{t('common.noTags')}
				</li>
			{/each}
		</ul>
	</div>
</div>
<ManageTagsDialog bind:open={isManagingTags} />
<DeleteTagDialog bind:tag={deleting} />
<ColorDialog
	name={recoloring?.name ?? null}
	color={recoloring?.color ?? 'ash'}
	onpick={recolor}
	onclose={() => (recoloring = null)}
/>
