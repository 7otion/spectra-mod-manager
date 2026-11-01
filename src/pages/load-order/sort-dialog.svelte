<script lang="ts">
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';

	import { Button } from '@/components/ui/button';
	import * as Dialog from '@/components/ui/dialog';

	import { gameUiFor } from '@/games/game-ui';
	import { t } from '@/lib/i18n';
	import {
		GamesStore,
		LoadOrderStore,
		type SortMove,
		type SortPlan,
	} from '@/lib/store';

	let { open = $bindable(false) }: { open: boolean } = $props();

	const gamesStore = GamesStore.get();
	const loadOrderStore = LoadOrderStore.get();

	const gameUi = $derived(gameUiFor(gamesStore.current?.family));

	let plan = $state.raw<SortPlan | null>(null);
	let isApplying = $state(false);
	let request = 0;

	const profileName = $derived(loadOrderStore.profile?.name ?? '');
	const firstReason = $derived(
		plan?.moves.find((move) => move.requiredBy) ?? null
	);

	$effect(() => {
		if (!open) {
			plan = null;
			return;
		}
		const id = ++request;
		plan = null;
		void untrack(() => loadOrderStore.planSort()).then((result) => {
			if (id === request) plan = result;
		});
	});

	function reasonOf(move: SortMove): string {
		if (move.isSeparator) return t('loadOrder.sort.reasonSeparator');
		if (move.requiredBy)
			return t('loadOrder.sort.reasonRequired', {
				mod: move.title,
				dependent: move.requiredBy,
			});
		return t(gameUi.sortReasonKey);
	}

	async function apply(): Promise<void> {
		if (!plan || isApplying) return;
		isApplying = true;
		try {
			const applied = plan;
			const undo = await loadOrderStore.applySort(applied);
			open = false;
			toast.success(
				t('loadOrder.sort.applied', { count: applied.moves.length }),
				{
					action: {
						label: t('common.undo'),
						onClick: () => void undo(),
					},
				}
			);
		} finally {
			isApplying = false;
		}
	}
</script>

{#snippet column(title: string, moves: readonly SortMove[], isAfter: boolean)}
	<div class="flex min-w-0 flex-col gap-1">
		<span class="text-2xs font-semibold text-muted-foreground uppercase">
			{title}
		</span>
		{#each moves as move (move.key)}
			<div
				class="flex h-7 items-center gap-2 rounded-sm bg-fill-1 px-2 text-sm"
			>
				<span
					class="w-8 shrink-0 font-mono text-xs text-muted-foreground"
				>
					{isAfter ? move.to : move.from}
				</span>
				<span class="min-w-0 flex-1 truncate text-foreground">
					{move.title}
				</span>
				{#if !isAfter}
					{#if move.to > move.from}
						<ArrowDownIcon
							class="size-3.5 shrink-0 text-status-win"
						/>
					{:else}
						<ArrowUpIcon
							class="size-3.5 shrink-0 text-status-win"
						/>
					{/if}
				{/if}
			</div>
		{/each}
	</div>
{/snippet}

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-[640px]">
		<Dialog.Header>
			<Dialog.Title>
				{t('loadOrder.sort.title', { profile: profileName })}
			</Dialog.Title>
			<Dialog.Description
				>{t('loadOrder.sort.description')}</Dialog.Description
			>
		</Dialog.Header>
		<p class="text-sm text-muted-foreground">{t(gameUi.sortHintKey)}</p>
		{#if plan}
			{#if plan.moves.length}
				<div class="grid max-h-80 grid-cols-2 gap-4 overflow-y-auto">
					{@render column(
						t('loadOrder.sort.now'),
						[...plan.moves].sort((a, b) => a.from - b.from),
						false
					)}
					{@render column(
						t('loadOrder.sort.after'),
						[...plan.moves].sort((a, b) => a.to - b.to),
						true
					)}
				</div>
				<p class="text-sm">
					<b class="font-semibold text-status-win">
						{t('loadOrder.sort.moves', {
							count: plan.moves.length,
						})}
					</b>
					{#if firstReason}
						{reasonOf(firstReason)}
					{/if}
				</p>
			{:else}
				<p class="py-6 text-center text-sm text-muted-foreground">
					{t('loadOrder.sort.noMoves')}
				</p>
			{/if}
		{:else}
			<p class="py-6 text-center text-sm text-muted-foreground">
				{t('loadOrder.sort.planning')}
			</p>
		{/if}
		<Dialog.Footer class="sm:items-center">
			{#if plan}
				<span class="mr-auto text-xs text-muted-foreground">
					{t('loadOrder.sort.checked', {
						checked: plan.checked,
						unchanged: plan.checked - plan.moves.length,
					})}
				</span>
			{/if}
			<Dialog.Close>
				{#snippet child({ props })}
					<Button {...props} variant="ghost"
						>{t('common.cancel')}</Button
					>
				{/snippet}
			</Dialog.Close>
			<Button
				disabled={!plan || !plan.moves.length || isApplying}
				onclick={apply}
			>
				{t('loadOrder.sort.apply', { count: plan?.moves.length ?? 0 })}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
