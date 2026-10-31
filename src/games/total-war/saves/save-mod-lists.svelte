<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';

	import { Button } from '@/components/ui/button';
	import * as Tabs from '@/components/ui/tabs';

	import { t } from '@/lib/i18n';
	import type { Mod, Save } from '@/lib/models';
	import {
		LoadOrderStore,
		ProfilesStore,
		SavesStore,
		WorkshopDownloadsStore,
		type Compatibility,
		type MissingItem,
		type MissingReason,
		type WantedMod,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	import { campaignOf } from './total-war-saves-store.svelte';

	type Props = {
		save: Save;
		compatibility: Compatibility;
	};

	type TabKey = 'missing' | 'extra' | 'moved' | 'saveMods';

	let { save, compatibility }: Props = $props();

	const REASONS: readonly MissingReason[] = ['gone', 'notInProfile', 'off'];
	const DOTS: Record<MissingReason, string> = {
		gone: 'bg-status-missing',
		notInProfile: 'bg-status-warn',
		off: 'bg-quiet-1',
	};
	const ROW =
		'grid h-8 grid-cols-[minmax(0,1fr)_auto_auto] items-center gap-2.5 rounded-md py-0 pr-1 pl-[15px] text-sm hover:bg-fill-1';
	const NUMBERED_ROW = 'grid-cols-[auto_minmax(0,1fr)_auto] pl-1';

	const loadOrderStore = LoadOrderStore.get();
	const profilesStore = ProfilesStore.get();
	const savesStore = SavesStore.get();
	const workshopDownloadsStore = WorkshopDownloadsStore.get();

	const profileName = $derived(profilesStore.active?.name ?? '');
	const modTurns = $derived(campaignOf(save)?.mod_turns ?? {});
	const startingMods = $derived(
		compatibility.wanted.filter((item) => item.isOrderKnown)
	);
	const lateMods = $derived(
		compatibility.wanted
			.filter((item) => !item.isOrderKnown)
			.sort((a, b) => (modTurns[a.key] ?? 0) - (modTurns[b.key] ?? 0))
	);
	const groups = $derived(
		REASONS.map((reason) => ({
			reason,
			items: compatibility.missing.filter(
				(item) => item.reason === reason
			),
		})).filter((group) => group.items.length)
	);
	const tabs = $derived<{ key: TabKey; count: number; color: string }[]>([
		{
			key: 'missing',
			count: compatibility.missing.length,
			color: 'text-status-missing',
		},
		{
			key: 'extra',
			count: compatibility.extra.length,
			color: 'text-status-warn',
		},
		{
			key: 'moved',
			count: compatibility.moved.length,
			color: 'text-status-warn',
		},
		{ key: 'saveMods', count: compatibility.wanted.length, color: '' },
	]);
	let chosenTab = $state<TabKey | null>(null);
	const tab = $derived<TabKey>(
		chosenTab ?? tabs.find((item) => item.count > 0)?.key ?? 'missing'
	);

	function resubscribe(items: readonly WantedMod[]): void {
		void workshopDownloadsStore.subscribe(
			items.flatMap((item) =>
				item.steamRef
					? [{ source_ref: item.steamRef, title: item.title }]
					: []
			)
		);
	}

	function add(items: readonly MissingItem[]): void {
		void loadOrderStore.appendMods(
			profilesStore.active!.id,
			items.flatMap((item) => item.wanted.mod ?? [])
		);
	}

	function turnOn(items: readonly MissingItem[]): void {
		void loadOrderStore.setEnabled(
			items.flatMap((item) =>
				item.wanted.mod
					? (loadOrderStore.slotsByModId[item.wanted.mod.id] ?? [])
					: []
			),
			true
		);
	}

	function groupAction(reason: MissingReason, items: readonly MissingItem[]) {
		switch (reason) {
			case 'gone': {
				const steam = items.filter((item) => item.wanted.steamRef);
				return steam.length
					? {
							label: t('saves.details.resubscribeAll', {
								count: steam.length,
							}),
							run: () =>
								resubscribe(steam.map((item) => item.wanted)),
						}
					: null;
			}
			case 'notInProfile':
				return {
					label: t('saves.details.addAll', { count: items.length }),
					run: () => add(items),
				};
			case 'off':
				return {
					label: t('saves.details.turnOnAll', {
						count: items.length,
					}),
					run: () => turnOn(items),
				};
		}
	}
</script>

{#snippet modName(mod: Mod | null, text: string)}
	{#if mod}
		<button
			type="button"
			class="min-w-0 cursor-pointer truncate border-0 bg-transparent p-0 text-left text-foreground hover:underline hover:decoration-white/40 hover:underline-offset-3"
			onclick={() => savesStore.openDetails(mod)}
		>
			{text}
		</button>
	{:else}
		<span class="truncate text-foreground">{text}</span>
	{/if}
{/snippet}

{#snippet name(item: WantedMod)}
	{#if item.packName}
		<span class="truncate font-mono text-xs text-foreground">
			{item.packName}
		</span>
	{:else}
		{@render modName(item.mod, item.title)}
	{/if}
{/snippet}

{#snippet position(text: string)}
	<span
		class="w-[4ch] text-center font-mono text-orange-100 italic tabular-nums"
	>
		{text}
	</span>
{/snippet}

{#snippet turn(item: WantedMod)}
	{@const addedTurn = item.isOrderKnown ? undefined : modTurns[item.key]}
	{#if addedTurn !== undefined}
		<span class="font-mono text-xs whitespace-nowrap text-status-warn">
			{t('saves.details.addedTurn', { turn: addedTurn })}
		</span>
	{:else}
		<span></span>
	{/if}
{/snippet}

{#snippet nothing()}
	<li class="px-[15px] py-2 text-sm text-quiet-1">
		{t('saves.details.nothingHere')}
	</li>
{/snippet}

{#snippet missingAction(item: MissingItem)}
	{@const mod = item.wanted.mod}
	{#if item.reason === 'gone'}
		{#if item.wanted.steamRef}
			<Button
				variant="secondary"
				size="xs"
				onclick={() => resubscribe([item.wanted])}
			>
				{t('saves.details.resubscribe')}
			</Button>
		{:else if mod?.page_url}
			<Button
				variant="secondary"
				size="xs"
				onclick={() => openUrl(mod.page_url!)}
			>
				{t('saves.details.openOnNexus')}
			</Button>
		{:else}
			<span
				class="text-xs whitespace-nowrap text-quiet-2 italic"
				title={t('saves.details.sourceUnknownHint')}
			>
				{t('saves.details.sourceUnknown')}
			</span>
		{/if}
	{:else if item.reason === 'notInProfile'}
		<Button variant="secondary" size="xs" onclick={() => add([item])}>
			{t('saves.details.add')}
		</Button>
	{:else}
		<Button variant="secondary" size="xs" onclick={() => turnOn([item])}>
			{t('saves.details.turnOn')}
		</Button>
	{/if}
{/snippet}

<Tabs.Root
	bind:value={() => tab, (value) => (chosenTab = value as TabKey)}
	class="flex min-h-0 flex-1 flex-col gap-0"
>
	<div class="shrink-0 border-y border-card-div bg-card-2 px-2.5 py-2">
		<Tabs.List variant="default" class="h-auto gap-0.5 bg-transparent p-0">
			{#each tabs as item (item.key)}
				<Tabs.Trigger
					value={item.key}
					class="h-7 flex-none rounded-full px-3 text-sm text-quiet-1"
				>
					{t(`saves.details.${item.key}`)}
					<span
						class={cn(
							'font-mono text-xs font-medium',
							item.key !== 'saveMods' &&
								item.count > 0 &&
								item.color
						)}>{item.count}</span
					>
				</Tabs.Trigger>
			{/each}
		</Tabs.List>
	</div>

	<div class="min-h-0 flex-1 overflow-y-auto px-2.5 py-2">
		<Tabs.Content value="missing">
			{#if compatibility.verdict === 'ok'}
				<div
					class="flex items-start gap-3 rounded-[10px] bg-status-ok/7 p-3.5 text-status-ok"
				>
					<CircleCheckIcon class="size-4 shrink-0" />
					<div>
						<b class="text-md text-foreground">
							{t('saves.details.allGood')}
						</b>
						<p class="m-0 mt-0.5 text-sm text-quiet-1">
							{t('saves.details.allGoodHint', {
								count: compatibility.wanted.length,
								profile: profileName,
							})}
						</p>
					</div>
				</div>
			{:else if !groups.length}
				<ul class="m-0 p-0">{@render nothing()}</ul>
			{/if}
			{#each groups as group (group.reason)}
				{@const action = groupAction(group.reason, group.items)}
				<div class="mb-2">
					<div class="flex h-7.5 items-center gap-2 text-sm">
						<span
							class={cn(
								'size-[7px] shrink-0 rounded-full',
								DOTS[group.reason]
							)}
						></span>
						<b class="font-bold"
							>{t(`saves.details.${group.reason}`)}</b
						>
						<span class="font-mono text-xs text-quiet-1">
							{group.items.length}
						</span>
						<span class="flex-1"></span>
						{#if action}
							<Button
								variant="ghost"
								size="sm"
								onclick={action.run}
							>
								{action.label}
							</Button>
						{/if}
					</div>
					<ul class="m-0 p-0">
						{#each group.items as item (item.wanted.key)}
							<li class={ROW}>
								{@render name(item.wanted)}
								{@render turn(item.wanted)}
								{@render missingAction(item)}
							</li>
						{/each}
					</ul>
				</div>
			{/each}
		</Tabs.Content>

		<Tabs.Content value="extra">
			<ul class="m-0 p-0">
				{#each compatibility.extra as row (row.mod.id)}
					<li class={cn(ROW, 'grid-cols-[minmax(0,1fr)]')}>
						{@render modName(row.mod, row.mod.displayTitle)}
					</li>
				{:else}
					{@render nothing()}
				{/each}
			</ul>
		</Tabs.Content>

		<Tabs.Content value="moved">
			<ul class="m-0 p-0">
				{#each compatibility.moved as item (item.row.mod.id)}
					<li class={cn(ROW, NUMBERED_ROW)}>
						{@render position(String(item.to))}
						{@render modName(
							item.row.mod,
							item.row.mod.displayTitle
						)}
						<span class="font-mono text-xs text-detail-soft">
							{t('saves.details.movedWas', { number: item.from })}
						</span>
					</li>
				{:else}
					{@render nothing()}
				{/each}
			</ul>
		</Tabs.Content>

		<Tabs.Content value="saveMods">
			<ul class="m-0 p-0">
				{#each startingMods as item, index (item.key)}
					<li class={cn(ROW, NUMBERED_ROW)}>
						{@render position(String(index + 1))}
						{@render name(item)}
					</li>
				{/each}
			</ul>
			{#if lateMods.length}
				<div class="mt-2 flex h-7.5 items-center gap-2 text-sm">
					<span
						class="size-[7px] shrink-0 rounded-full bg-status-warn"
					></span>
					<b class="font-bold">{t('saves.details.lateHeading')}</b>
					<span class="text-xs text-detail-soft">
						{t('saves.details.lateHint')}
					</span>
				</div>
				<ul class="m-0 p-0">
					{#each lateMods as item (item.key)}
						<li class={cn(ROW, NUMBERED_ROW)}>
							{@render position('—')}
							{@render name(item)}
							{@render turn(item)}
						</li>
					{/each}
				</ul>
			{/if}
		</Tabs.Content>
	</div>
</Tabs.Root>
