<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import CheckIcon from '@lucide/svelte/icons/check';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import EyeOffIcon from '@lucide/svelte/icons/eye-off';
	import LoaderCircleIcon from '@lucide/svelte/icons/loader-circle';

	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import { sourceIcon } from '@/lib/mod-table/mod-source-icon.svelte';
	import type { ModDependency } from '@/lib/models';
	import {
		GamesStore,
		LibraryStore,
		NoticesStore,
		type MissingNotice,
	} from '@/lib/store';

	import { NOTICE_CATEGORY_LOOKS } from './category-looks';
	import { categoryIcon } from './notice-parts.svelte';

	const SHOWN_DEPENDANTS = 3;

	type Props = {
		notice: MissingNotice;
		isResolved: boolean;
		isIgnored: boolean;
		onsubscribe: (requirements: readonly ModDependency[]) => void;
	};

	let { notice, isResolved, isIgnored, onsubscribe }: Props = $props();

	const gamesStore = GamesStore.get();
	const libraryStore = LibraryStore.get();
	const noticesStore = NoticesStore.get();

	let isExpanded = $state(false);

	const requirement = $derived(notice.requirement);
	const title = $derived(
		requirement.required_title ??
			t('modDetails.dependencies.unknownTitle', {
				id: requirement.required_ref,
			})
	);
	const isWorking = $derived(noticesStore.isWorking(notice));
	const isNexusPage = $derived(
		requirement.origin === 'nexus' && !requirement.isExternal
	);
	const hasPage = $derived(requirement.origin === 'steam' || isNexusPage);
	const dependants = $derived(
		isExpanded
			? notice.dependants
			: notice.dependants.slice(0, SHOWN_DEPENDANTS)
	);

	function openPage(): void {
		if (requirement.origin === 'steam')
			void libraryStore.openWorkshopItem(requirement.required_ref);
		else void openUrl(gamesStore.nexusPageUrl(requirement.required_ref));
	}
</script>

<li
	class={[
		'group/entry relative mx-0.5 grid grid-cols-[auto_minmax(0,1fr)] items-start gap-2.5 rounded-lg py-2 pr-1.5 pl-2',
		!isResolved && 'hover:bg-fill-1',
		isResolved && 'bg-status-ok/9',
	]}
>
	<span
		class="mt-0.5 grid size-thumb-compact place-items-center rounded-sm bg-fill-1"
		style:--c={NOTICE_CATEGORY_LOOKS.missing.color}
	>
		{@render categoryIcon('missing', 'size-4 text-(--c)')}
	</span>
	<span class="flex min-w-0 flex-col gap-px">
		<span class="flex items-baseline justify-between gap-1.5">
			{#if hasPage}
				<button
					type="button"
					class="min-w-0 cursor-pointer truncate text-left text-sm font-semibold text-foreground decoration-foreground-4 underline-offset-3 group-hover/entry:underline hover:underline"
					onclick={openPage}
				>
					{title}
				</button>
			{:else}
				<span
					class="min-w-0 truncate text-sm font-semibold text-foreground"
				>
					{title}
				</span>
			{/if}
			{#if requirement.origin !== 'game'}
				<span class="shrink-0 text-2xs text-foreground-4">
					{t(`library.sources.${requirement.origin}`)}
				</span>
			{/if}
		</span>
		{#if isResolved}
			<span class="text-xs leading-[1.42] text-status-ok">
				<CheckIcon class="-mt-px mr-1 inline size-3.5" />
				{t('notices.resolved.missing')}
			</span>
		{:else if isWorking}
			<span class="text-xs leading-[1.42] text-foreground-2">
				<Message key="notices.reason.subscribing" values={{ title }}>
					{#snippet value(text)}
						<b class="font-semibold text-foreground">{text}</b>
					{/snippet}
				</Message>
			</span>
		{:else}
			<span class="text-xs leading-[1.42] text-foreground-2">
				{t('notices.reason.neededBy')}
			</span>
			<ul class="flex flex-col">
				{#each dependants as dependant (dependant.id)}
					<li class="flex min-w-0">
						<button
							type="button"
							class="min-w-0 cursor-pointer truncate text-left text-[13px] font-semibold text-foreground decoration-foreground-4 underline-offset-3 hover:underline"
							onclick={() => noticesStore.openDetails(dependant)}
						>
							{dependant.displayTitle}
						</button>
					</li>
				{/each}
			</ul>
			{#if !isExpanded && notice.dependants.length > SHOWN_DEPENDANTS}
				<Button
					variant="ghost"
					size="xs"
					class="-ml-2 self-start text-muted-foreground"
					onclick={() => (isExpanded = true)}
				>
					{t('notices.showMore', {
						count: notice.dependants.length - SHOWN_DEPENDANTS,
					})}
				</Button>
			{/if}
		{/if}
		{#if !isResolved}
			<span class="flex items-center gap-1 pt-1.5">
				{#if isIgnored}
					<Button
						variant="secondary"
						size="xs-tall"
						onclick={() => noticesStore.unignore(notice)}
					>
						<EyeIcon />
						{t('notices.actions.stopIgnoring')}
					</Button>
				{:else if requirement.origin === 'steam'}
					<Button
						variant="secondary"
						size="xs-tall"
						disabled={isWorking}
						onclick={() => onsubscribe([requirement])}
					>
						{#if isWorking}
							<LoaderCircleIcon class="animate-spin" />
							{t('notices.actions.subscribing')}
						{:else}
							<DownloadIcon />
							{t('notices.actions.subscribe', { count: 1 })}
						{/if}
					</Button>
				{:else if isNexusPage}
					<Button
						variant="secondary"
						size="xs-tall"
						onclick={() =>
							openUrl(
								gamesStore.nexusPageUrl(
									requirement.required_ref
								)
							)}
					>
						{@render sourceIcon('nexus', 14)}
						{t('notices.actions.downloadFromNexus', { count: 1 })}
					</Button>
				{/if}
				{#if !isIgnored}
					<Button
						variant="ghost"
						size="xs-tall"
						class="text-muted-foreground opacity-0 group-focus-within/entry:opacity-100 group-hover/entry:opacity-100"
						onclick={() => noticesStore.ignore(notice)}
					>
						<EyeOffIcon />
						{t('notices.actions.ignore')}
					</Button>
				{/if}
			</span>
		{/if}
	</span>
</li>
