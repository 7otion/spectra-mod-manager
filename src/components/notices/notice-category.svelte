<script lang="ts">
	import ArrowUpDownIcon from '@lucide/svelte/icons/arrow-up-down';
	import CheckCheckIcon from '@lucide/svelte/icons/check-check';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import PowerIcon from '@lucide/svelte/icons/power';

	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import type { Mod, ModDependency } from '@/lib/models';
	import {
		GroupsStore,
		LoadOrderStore,
		NOTICE_CATEGORY_RULES,
		NoticesStore,
		type Notice,
		type NoticeCategory,
		type OrderNotice,
	} from '@/lib/store';

	import { NOTICE_CATEGORY_LOOKS } from './category-looks';
	import MissingNoticeEntry from './missing-notice-entry.svelte';
	import NoticeEntry from './notice-entry.svelte';
	import { categoryIcon, scopeChip } from './notice-parts.svelte';

	type Props = {
		category: NoticeCategory;
		notices: readonly Notice[];
		resolved: readonly Notice[];
		isIgnored?: boolean;
		onremove: (mod: Mod) => void;
		onsubscribe: (requirements: readonly ModDependency[]) => void;
	};

	const FOLDED_ENTRIES = 2;

	let {
		category,
		notices,
		resolved,
		isIgnored = false,
		onremove,
		onsubscribe,
	}: Props = $props();

	const groupsStore = GroupsStore.get();
	const loadOrderStore = LoadOrderStore.get();
	const noticesStore = NoticesStore.get();

	const rule = $derived(NOTICE_CATEGORY_RULES[category]);
	const look = $derived(NOTICE_CATEGORY_LOOKS[category]);

	let isExpanded = $state(false);
	let isConfirmingSeen = $state(false);
	let isConfirmingMoveAll = $state(false);
	let moving = $state.raw<OrderNotice | null>(null);

	const groupedMoves = $derived(
		notices.filter(
			(notice) =>
				notice.category === 'order' &&
				loadOrderStore.moveOf(notice.mod, notice.requirement)?.kind !==
					'entry'
		).length
	);

	const isCollapsed = $derived(noticesStore.collapsed.has(category));
	const all = $derived([...notices, ...resolved]);
	const resolvedKeys = $derived(
		Map.groupBy(resolved, (notice) => notice.key)
	);
	const isEmpty = $derived(!all.length);
	const hasActions = $derived(!isIgnored && notices.length > 0);
	const shown = $derived(
		rule.group === 'know' && !isExpanded
			? all.slice(0, FOLDED_ENTRIES)
			: all
	);
	const moveText = $derived.by(() => {
		if (!moving) return '';
		const move = loadOrderStore.moveOf(moving.mod, moving.requirement);
		if (!move) return '';
		switch (move.kind) {
			case 'group':
				return t('notices.moveToFix.group', {
					group: move.group!.name,
					count: groupsStore.linkedProfiles(move.group!).length,
				});
			case 'block':
				return t('notices.moveToFix.block', {
					group: move.group!.name,
					profile: move.profile.name,
				});
			case 'entry':
				return t('notices.moveToFix.entry', {
					profile: move.profile.name,
				});
		}
	});

	async function moveToFix(): Promise<void> {
		const notice = moving!;
		moving = null;
		await loadOrderStore.moveAfter(notice.mod, notice.requirement);
	}

	async function moveAllToFix(): Promise<void> {
		isConfirmingMoveAll = false;
		await noticesStore.moveAllToFix();
	}

	async function markAllSeen(): Promise<void> {
		isConfirmingSeen = false;
		await noticesStore.markAllSeen();
	}
</script>

<section
	id="notice-{category}"
	style:--c={look.color}
	class={[
		'mb-1.5 rounded-[10px] bg-white/[0.022]',
		!isCollapsed && !isEmpty && 'pb-1',
		isEmpty &&
			'bg-transparent shadow-[inset_0_0_0_1px_rgba(255,255,255,0.05)]',
	]}
>
	<header
		class={[
			'flex gap-2 pr-1.5 pl-2',
			isEmpty ? 'items-start py-2.5' : 'h-10 items-center',
		]}
	>
		{#if !isEmpty}
			<button
				type="button"
				class="grid size-5 shrink-0 cursor-pointer place-items-center text-muted-foreground hover:text-foreground"
				aria-expanded={!isCollapsed}
				aria-label={t(`notices.categories.${category}.name`)}
				onclick={() => noticesStore.toggleCollapsed(category)}
			>
				{#if isCollapsed}
					<ChevronRightIcon class="size-4" />
				{:else}
					<ChevronDownIcon class="size-4" />
				{/if}
			</button>
		{/if}
		{@render categoryIcon(
			category,
			['size-4 shrink-0 text-(--c)', isEmpty && 'mt-0.5'].join(' ')
		)}
		<span class="flex min-w-0 flex-1 flex-col gap-0.5">
			<span class="flex items-center gap-2">
				<span class="truncate text-[13px] font-bold">
					{t(`notices.categories.${category}.name`)}
				</span>
				<span class="font-mono text-2xs text-muted-foreground">
					{notices.length}
				</span>
			</span>
			{#if isEmpty}
				<span class="text-xs leading-[1.45] text-muted-foreground">
					{t(`notices.categories.${category}.description`)}
				</span>
			{/if}
		</span>
		{#if isEmpty}
			{@render scopeChip(rule.scope)}
		{/if}
		{#if category === 'missing' && hasActions}
			<Button
				variant="ghost"
				size="xs"
				disabled={!noticesStore.toSubscribe(
					noticesStore.missingRequirements
				).length}
				onclick={() => onsubscribe(noticesStore.missingRequirements)}
			>
				<DownloadIcon />
				{t('notices.actions.subscribeAll')}
			</Button>
		{:else if category === 'inactive' && hasActions}
			<Button
				variant="ghost"
				size="xs"
				onclick={() => noticesStore.loadAll()}
			>
				<PowerIcon />
				{t('notices.actions.loadAll')}
			</Button>
		{:else if category === 'order' && hasActions}
			<Button
				variant="ghost"
				size="xs"
				onclick={() => (isConfirmingMoveAll = true)}
			>
				<ArrowUpDownIcon />
				{t('notices.actions.moveAllToFix')}
			</Button>
		{:else if category === 'steam' && hasActions}
			<Button
				variant="ghost"
				size="xs"
				onclick={() => (isConfirmingSeen = true)}
			>
				<CheckCheckIcon />
				{t('notices.actions.markAllSeen')}
			</Button>
		{/if}
	</header>
	{#if !isCollapsed && !isEmpty}
		<ul class="flex flex-col">
			{#each shown as notice (notice.key)}
				{#if notice.category === 'missing'}
					<MissingNoticeEntry
						{notice}
						isResolved={resolvedKeys.has(notice.key)}
						{isIgnored}
						{onsubscribe}
					/>
				{:else}
					<NoticeEntry
						{notice}
						isResolved={resolvedKeys.has(notice.key)}
						{isIgnored}
						{onremove}
						onmove={(orderNotice) => (moving = orderNotice)}
					/>
				{/if}
			{/each}
		</ul>
		{#if all.length > shown.length}
			<div class="pt-0.5 pr-2 pb-1 pl-14">
				<Button
					variant="ghost"
					size="xs"
					class="text-muted-foreground"
					onclick={() => (isExpanded = true)}
				>
					{t('notices.showMore', {
						count: all.length - shown.length,
					})}
				</Button>
			</div>
		{/if}
	{/if}
</section>

{#if category === 'order'}
	<AlertDialog.Root bind:open={isConfirmingMoveAll}>
		<AlertDialog.Content>
			<AlertDialog.Header>
				<AlertDialog.Title>
					{t('notices.moveAllToFix.title', { count: notices.length })}
				</AlertDialog.Title>
				<AlertDialog.Description>
					{t('notices.moveAllToFix.description')}
					{#if groupedMoves}
						{t('notices.moveAllToFix.groups', {
							count: groupedMoves,
						})}
					{/if}
				</AlertDialog.Description>
			</AlertDialog.Header>
			<AlertDialog.Footer>
				<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
				<AlertDialog.Action onclick={moveAllToFix}>
					{t('notices.moveAllToFix.confirm')}
				</AlertDialog.Action>
			</AlertDialog.Footer>
		</AlertDialog.Content>
	</AlertDialog.Root>
	<AlertDialog.Root
		open={moving !== null}
		onOpenChange={(isOpen) => !isOpen && (moving = null)}
	>
		<AlertDialog.Content>
			<AlertDialog.Header>
				<AlertDialog.Title>
					{t('notices.moveToFix.title', {
						mod: moving?.mod.displayTitle ?? '',
						requirement: moving?.requirement.displayTitle ?? '',
					})}
				</AlertDialog.Title>
				<AlertDialog.Description>{moveText}</AlertDialog.Description>
			</AlertDialog.Header>
			<AlertDialog.Footer>
				<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
				<AlertDialog.Action onclick={moveToFix}>
					{t('notices.moveToFix.confirm')}
				</AlertDialog.Action>
			</AlertDialog.Footer>
		</AlertDialog.Content>
	</AlertDialog.Root>
{:else if category === 'steam'}
	<AlertDialog.Root bind:open={isConfirmingSeen}>
		<AlertDialog.Content>
			<AlertDialog.Header>
				<AlertDialog.Title>
					{t('notices.markAllSeen.title', { count: notices.length })}
				</AlertDialog.Title>
				<AlertDialog.Description>
					{t('notices.markAllSeen.description')}
				</AlertDialog.Description>
			</AlertDialog.Header>
			<AlertDialog.Footer>
				<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
				<AlertDialog.Action onclick={markAllSeen}>
					{t('notices.markAllSeen.confirm')}
				</AlertDialog.Action>
			</AlertDialog.Footer>
		</AlertDialog.Content>
	</AlertDialog.Root>
{/if}
