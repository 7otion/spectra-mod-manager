<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import ArrowUpDownIcon from '@lucide/svelte/icons/arrow-up-down';
	import CheckIcon from '@lucide/svelte/icons/check';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import LoaderCircleIcon from '@lucide/svelte/icons/loader-circle';
	import LocateIcon from '@lucide/svelte/icons/locate';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import PowerIcon from '@lucide/svelte/icons/power';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import ModCover from '@/lib/mod-table/mod-cover.svelte';
	import { sourceIcon } from '@/lib/mod-table/mod-source-icon.svelte';
	import type { Mod, ModDependency } from '@/lib/models';
	import {
		GamesStore,
		LibraryStore,
		NoticesStore,
		type Notice,
		type OrderNotice,
	} from '@/lib/store';

	import { NOTICE_CATEGORY_LOOKS } from './category-looks';
	import { reason } from './notice-parts.svelte';

	type Props = {
		notice: Notice;
		isResolved: boolean;
		onremove: (mod: Mod) => void;
		onsubscribe: (requirements: readonly ModDependency[]) => void;
		onmove: (notice: OrderNotice) => void;
	};

	let { notice, isResolved, onremove, onsubscribe, onmove }: Props = $props();

	const gamesStore = GamesStore.get();
	const libraryStore = LibraryStore.get();
	const noticesStore = NoticesStore.get();

	const mod = $derived(notice.mod);
	const isSeenKind = $derived(
		notice.category === 'steam' || notice.category === 'nexus'
	);
	const isSeen = $derived(isResolved && isSeenKind);
	const isFixed = $derived(isResolved && !isSeenKind);
	const isWorking = $derived(
		notice.category === 'missing' && noticesStore.isWorking(notice)
	);
	const rightLabel = $derived.by(() => {
		if (notice.category === 'order')
			return t('notices.number', { number: notice.number });
		if (notice.category === 'duplicate')
			return t('notices.number', { number: notice.slots[0].number });
		return t(`library.sources.${mod.source}`);
	});
	const resolvedText = $derived.by(() => {
		switch (notice.category) {
			case 'missing':
				return t('notices.resolved.missing');
			case 'inactive':
				return t('notices.resolved.inactive');
			case 'broken':
				return t('notices.resolved.broken');
			case 'order':
				return t('notices.resolved.order', {
					title: notice.requirement.displayTitle,
				});
			case 'duplicate':
				return t('notices.resolved.duplicate');
			case 'steam':
				return t('notices.resolved.steam');
			case 'nexus':
				return t('notices.resolved.nexus');
		}
	});
</script>

<li
	class={[
		'group/entry relative mx-0.5 grid grid-cols-[auto_minmax(0,1fr)] items-start gap-2.5 rounded-lg py-2 pr-1.5 pl-2',
		!isResolved && 'hover:bg-fill-1',
		isSeen && 'opacity-50',
		isFixed && 'bg-status-ok/9',
	]}
>
	{#if isSeenKind && !isResolved}
		<span
			class="absolute top-4 -left-px size-1.5 rounded-full bg-status-update"
		></span>
	{/if}
	<span class="mt-0.5"><ModCover {mod} size="compact" /></span>
	<span class="flex min-w-0 flex-col gap-px">
		<span class="flex items-baseline justify-between gap-1.5">
			<button
				type="button"
				class="min-w-0 cursor-pointer truncate text-sm font-semibold text-foreground decoration-foreground-4 underline-offset-3 group-hover/entry:underline hover:underline"
				onclick={() => noticesStore.openDetails(mod)}
			>
				{mod.displayTitle}
			</button>
			<span class="shrink-0 text-2xs text-foreground-4">{rightLabel}</span
			>
		</span>
		<span
			class={[
				'text-xs leading-[1.42] text-foreground-2',
				isFixed && 'text-status-ok',
			]}
		>
			{#if isResolved}
				{#if isFixed}
					<CheckIcon class="-mt-px mr-1 inline size-3.5" />
				{/if}
				{resolvedText}
			{:else if notice.category === 'missing' && isWorking}
				<Message
					key="notices.reason.subscribing"
					values={{
						title:
							notice.requirements[0].required_title ??
							notice.requirements[0].required_ref,
					}}
				>
					{#snippet value(text)}
						<b class="font-semibold text-foreground">{text}</b>
					{/snippet}
				</Message>
			{:else}
				{@render reason(notice)}
				{#if notice.category === 'order' && notice.origin === 'game'}
					<span class="mt-1 block text-[13px] text-muted-foreground">
						<Message
							key="notices.reason.orderGame"
							values={{ title: notice.requirement.displayTitle }}
						>
							{#snippet value(text)}
								<i class="text-orange-100">{text}</i>
							{/snippet}
						</Message>
					</span>
				{/if}
			{/if}
		</span>
		{#if !isResolved}
			<span class="flex items-center gap-1 pt-1.5">
				{#if notice.category === 'missing'}
					{@const subscribable = notice.requirements.filter(
						(requirement) => requirement.origin === 'steam'
					)}
					{@const nexusPages = notice.requirements.filter(
						(requirement) =>
							requirement.origin === 'nexus' &&
							!requirement.isExternal
					)}
					{#if subscribable.length}
						<Button
							variant="secondary"
							size="xs-tall"
							disabled={isWorking}
							onclick={() => onsubscribe(subscribable)}
						>
							{#if isWorking}
								<LoaderCircleIcon class="animate-spin" />
								{t('notices.actions.subscribing')}
							{:else}
								<DownloadIcon />
								{t('notices.actions.subscribe', {
									count: subscribable.length,
								})}
							{/if}
						</Button>
					{/if}
					{#if nexusPages.length}
						<Button
							variant="secondary"
							size="xs-tall"
							onclick={() => {
								for (const requirement of nexusPages)
									void openUrl(
										gamesStore.nexusPageUrl(
											requirement.required_ref
										)
									);
							}}
						>
							{@render sourceIcon('nexus', 14)}
							{t('notices.actions.downloadFromNexus', {
								count: nexusPages.length,
							})}
						</Button>
					{/if}
				{:else if notice.category === 'inactive'}
					{@const inactiveNotice = notice}
					{@const off = notice.requirements.filter(
						({ slot }) => slot
					)}
					{@const outside = notice.requirements.filter(
						({ slot }) => !slot
					)}
					{#if off.length}
						<Button
							variant="secondary"
							size="xs-tall"
							onclick={() =>
								noticesStore.switchOnRequirements([
									inactiveNotice,
								])}
						>
							<PowerIcon />
							{t('notices.actions.switchOn', {
								count: off.length,
							})}
						</Button>
					{/if}
					{#if outside.length}
						<Button
							variant="secondary"
							size="xs-tall"
							onclick={() =>
								noticesStore.addRequirements([inactiveNotice])}
						>
							<PlusIcon />
							{t('notices.actions.addToProfile', {
								count: outside.length,
							})}
						</Button>
					{/if}
				{:else if notice.category === 'broken'}
					{#if mod.isMissing}
						<Button
							variant="secondary"
							size="xs-tall"
							onclick={() => onremove(mod)}
						>
							<Trash2Icon />
							{t('notices.actions.remove')}
						</Button>
					{:else}
						<Button
							variant="secondary"
							size="xs-tall"
							disabled={!mod.folder}
							onclick={() => libraryStore.openFolder(mod)}
						>
							<FolderOpenIcon />
							{t('notices.actions.openFolder')}
						</Button>
					{/if}
				{:else if notice.category === 'order'}
					{@const orderNotice = notice}
					<Button
						variant="secondary"
						size="xs-tall"
						onclick={() => onmove(orderNotice)}
					>
						{#if notice.origin === 'steam'}
							{@render sourceIcon('steam', 14)}
						{/if}
						<ArrowUpDownIcon />
						{t('notices.actions.moveToFix')}
					</Button>
				{:else if notice.category === 'duplicate'}
					{#each notice.slots as slot (slot.mod.id)}
						<Button
							variant="secondary"
							size="xs-tall"
							onclick={() =>
								noticesStore.locateMod(
									slot.mod.id,
									NOTICE_CATEGORY_LOOKS.duplicate.color,
									'/load-order'
								)}
						>
							{@render sourceIcon(slot.mod.source, 14)}
							<LocateIcon />
							{t('notices.actions.showNumber', {
								number: t('notices.number', {
									number: slot.number,
								}),
							})}
						</Button>
					{/each}
				{:else if notice.category === 'nexus'}
					<Button
						variant="secondary"
						size="xs-tall"
						onclick={() => mod.page_url && openUrl(mod.page_url)}
					>
						<ExternalLinkIcon />
						{t('notices.actions.openOnNexus')}
					</Button>
					<Button
						variant="ghost"
						size="xs-tall"
						onclick={() => noticesStore.markSeen(mod)}
					>
						<CheckIcon />
						{t('notices.actions.seen')}
					</Button>
				{:else}
					<Button
						variant="secondary"
						size="xs-tall"
						onclick={() => noticesStore.markSeen(mod)}
					>
						<CheckIcon />
						{t('notices.actions.seen')}
					</Button>
				{/if}
				{#if notice.category !== 'duplicate'}
					<Button
						variant="ghost"
						size="xs-tall"
						class="text-muted-foreground opacity-0 group-focus-within/entry:opacity-100 group-hover/entry:opacity-100"
						onclick={() =>
							noticesStore.locate(
								notice,
								NOTICE_CATEGORY_LOOKS[notice.category].color
							)}
					>
						<LocateIcon />
						{t('notices.actions.showInTable')}
					</Button>
				{/if}
			</span>
		{/if}
	</span>
</li>
