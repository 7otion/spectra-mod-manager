<script lang="ts" module>
	import type { Mod, ModDependency } from '@/lib/models';
	import type { NoticeCategory } from '@/lib/notices/categories';
	import type { Notice } from '@/lib/store';

	type PopupLine = {
		key: string;
		notice: Notice;
		requirement: ModDependency | null;
	};

	export type FlagTarget = {
		anchor: HTMLElement;
		mod: Mod;
		category: NoticeCategory | null;
	};
</script>

<script lang="ts">
	import BellIcon from '@lucide/svelte/icons/bell';

	import {
		categoryIcon,
		reason,
	} from '@/components/notices/notice-parts.svelte';
	import * as Tooltip from '@/components/ui/tooltip';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import { NOTICE_CATEGORY_SPECS } from '@/lib/notices/categories';
	import { NoticesStore } from '@/lib/store';

	import { SHOWN_FLAGS } from './flag-pills.svelte';

	const SHOWN_LINES = 10;

	let { target }: { target: FlagTarget | null } = $props();

	const noticesStore = NoticesStore.get();

	const notices = $derived.by(() => {
		if (!target?.category) return [];
		const category = target.category;
		return noticesStore
			.noticesOf(target.mod)
			.filter((notice) => notice.category === category);
	});
	const lines = $derived(
		notices.flatMap((notice): PopupLine[] =>
			notice.category === 'missing'
				? notice.requirements.map((requirement) => ({
						key: `${notice.key}:${requirement.id}`,
						notice,
						requirement,
					}))
				: [{ key: notice.key, notice, requirement: null }]
		)
	);
	const hidden = $derived(
		target ? noticesStore.flagsOf(target.mod).slice(SHOWN_FLAGS - 1) : []
	);
</script>

<Tooltip.Root open={target !== null}>
	{#if target}
		<Tooltip.Content
			customAnchor={target.anchor}
			side="bottom"
			align="start"
			sideOffset={6}
			class="w-[300px] flex-col items-stretch gap-1.5 px-3 py-2.5 text-xs text-foreground-2"
		>
			{#if notices.length}
				{@const category = notices[0].category}
				<span
					class="flex items-center gap-2 text-[12.5px] font-bold text-foreground"
					style:--c={NOTICE_CATEGORY_SPECS[category].color}
				>
					{@render categoryIcon(
						category,
						'size-3.5 shrink-0 text-(--c)'
					)}
					{t(`notices.categories.${category}.name`)}
					{#if lines.length > 1}
						<span
							class="ml-auto font-mono text-[13px] font-normal text-(--c)"
						>
							{lines.length}
						</span>
					{/if}
				</span>
				{#if category === 'order'}
					<p class="leading-[1.45]">
						{t('notices.reason.mustLoadAfter')}
					</p>
					<div
						class="grid grid-cols-[minmax(0,1fr)_auto] gap-x-3 gap-y-0.5"
					>
						{#each lines.slice(0, SHOWN_LINES) as line (line.key)}
							{#if line.notice.category === 'order'}
								<span
									class="truncate text-[13px] font-semibold text-foreground"
								>
									{line.notice.requirement.displayTitle}
								</span>
								<span class="font-mono text-foreground-2">
									{t('notices.number', {
										number: line.notice.requirementNumber,
									})}
								</span>
							{/if}
						{/each}
					</div>
				{:else}
					{#each lines.slice(0, SHOWN_LINES) as line (line.key)}
						<p class="truncate leading-[1.45]">
							{#if line.requirement}
								<Message
									key="notices.reason.needs"
									values={{
										title:
											line.requirement.required_title ??
											t(
												'modDetails.dependencies.unknownTitle',
												{
													id: line.requirement
														.required_ref,
												}
											),
									}}
								>
									{#snippet value(text)}
										<b
											class="text-[13px] font-semibold text-foreground"
											>{text}</b
										>
									{/snippet}
								</Message>
							{:else}
								{@render reason(line.notice)}
							{/if}
						</p>
					{/each}
				{/if}
				{#if lines.length > SHOWN_LINES}
					<p class="text-muted-foreground">
						{t('notices.more', {
							count: lines.length - SHOWN_LINES,
						})}
					</p>
				{/if}
				<span
					class="flex items-center gap-1.5 border-t border-white/8 pt-1.5 text-[11.5px] text-muted-foreground"
				>
					<BellIcon class="size-3.5" />
					{t('notices.flagHint')}
				</span>
			{:else}
				<span
					class="flex items-center gap-2 text-[12.5px] font-bold text-foreground"
				>
					<BellIcon class="size-3.5" />
					{t('notices.moreFlags', { count: hidden.length })}
				</span>
				<p class="leading-[1.45]">
					{hidden
						.map((category) =>
							t(`notices.categories.${category}.name`)
						)
						.join(' · ')}
				</p>
				<span
					class="flex items-center gap-1.5 border-t border-white/8 pt-1.5 text-[11.5px] text-muted-foreground"
				>
					<BellIcon class="size-3.5" />
					{t('notices.moreHint')}
				</span>
			{/if}
		</Tooltip.Content>
	{/if}
</Tooltip.Root>
