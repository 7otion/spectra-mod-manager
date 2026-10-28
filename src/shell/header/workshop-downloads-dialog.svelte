<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import Minimize2Icon from '@lucide/svelte/icons/minimize-2';
	import XIcon from '@lucide/svelte/icons/x';

	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import * as Dialog from '@/components/ui/dialog';
	import * as Field from '@/components/ui/field';
	import { Progress } from '@/components/ui/progress';
	import { Spinner } from '@/components/ui/spinner';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import { WorkshopDownloadsStore, type WorkshopDownload } from '@/lib/store';
	import { cn } from '@/lib/utils';
	import { VirtualList } from '@/lib/virtual-list.svelte';

	const ROW_HEIGHT = 32;
	const LIST_PADDING = 4;

	const workshopDownloadsStore = WorkshopDownloadsStore.get();

	let onlyProblems = $state(false);
	let isConfirmingStop = $state(false);
	let viewport = $state<HTMLElement | null>(null);

	const rows = $derived(
		onlyProblems
			? workshopDownloadsStore.problems
			: workshopDownloadsStore.items
	);
	const virtualList = new VirtualList({
		count: () => rows.length,
		scrollElement: () => viewport,
		itemSize: () => ROW_HEIGHT,
		itemKey: (index) => rows[index]?.source_ref ?? index,
		paddingStart: LIST_PADDING,
		paddingEnd: LIST_PADDING,
	});
	const visibleRows = $derived(
		virtualList.items.flatMap((virtual) => {
			const item = rows[virtual.index];
			return item ? [{ item, top: virtual.start }] : [];
		})
	);
	const timeLeft = $derived.by(() => {
		const seconds = workshopDownloadsStore.secondsLeft;
		if (seconds === null) return null;
		if (seconds < 60) return t('workshopDownloads.lessThanMinute');
		return t('workshopDownloads.minutesLeft', {
			minutes: Math.ceil(seconds / 60),
		});
	});

	function statusText(item: WorkshopDownload): string {
		if (item.status === 'downloading' && item.total_bytes)
			return t('workshopDownloads.statuses.percent', {
				percent: Math.floor(
					(100 * item.downloaded_bytes) / item.total_bytes
				),
			});
		return t(`workshopDownloads.statuses.${item.status}`);
	}

	async function stop(): Promise<void> {
		isConfirmingStop = false;
		await workshopDownloadsStore.stop();
	}
</script>

<Dialog.Root
	bind:open={
		() => workshopDownloadsStore.isOpen,
		(isOpen) => (workshopDownloadsStore.isOpen = isOpen)
	}
>
	<Dialog.Content class="sm:max-w-[520px]" showCloseButton={false}>
		<Dialog.Header>
			<Dialog.Title>
				{workshopDownloadsStore.isFinished
					? t(
							`workshopDownloads.finished.${workshopDownloadsStore.kind}`
						)
					: t(
							`workshopDownloads.title.${workshopDownloadsStore.kind}`
						)}
			</Dialog.Title>
			<Dialog.Description>
				{t(
					`workshopDownloads.description.${workshopDownloadsStore.kind}`
				)}
			</Dialog.Description>
		</Dialog.Header>
		<Button
			variant="ghost"
			size="icon-sm"
			class="absolute top-4 right-4"
			aria-label={workshopDownloadsStore.isActive
				? t('workshopDownloads.minimise')
				: t('common.close')}
			onclick={() =>
				workshopDownloadsStore.isActive
					? (workshopDownloadsStore.isOpen = false)
					: workshopDownloadsStore.dismiss()}
		>
			{#if workshopDownloadsStore.isActive}
				<Minimize2Icon />
			{:else}
				<XIcon />
			{/if}
		</Button>

		<p class="flex items-baseline gap-2 text-sm text-muted-foreground">
			<Message
				key="workshopDownloads.done"
				values={{
					done: workshopDownloadsStore.done,
					total: workshopDownloadsStore.total,
				}}
			>
				{#snippet value(text)}
					<b class="text-xl font-semibold text-foreground">{text}</b>
				{/snippet}
			</Message>
			{#if workshopDownloadsStore.failed}
				<span>
					· {t('workshopDownloads.failed', {
						count: workshopDownloadsStore.failed,
					})}
				</span>
			{/if}
			{#if timeLeft}
				<span>· {timeLeft}</span>
			{/if}
		</p>
		{#if workshopDownloadsStore.isSteamSilent}
			<p class="text-sm text-status-warn">
				{t('workshopDownloads.steamSilent')}
			</p>
		{/if}
		<Progress
			value={workshopDownloadsStore.done + workshopDownloadsStore.failed}
			max={workshopDownloadsStore.total || 1}
		/>

		<div
			class="max-h-[min(300px,40vh)] min-w-0 overflow-y-auto rounded-lg bg-tone-1"
			bind:this={viewport}
		>
			{#if !rows.length}
				<p class="px-3 py-3 text-sm text-muted-foreground">
					{t('workshopDownloads.noProblems')}
				</p>
			{:else}
				<ul class="relative" style:height="{virtualList.totalSize}px">
					{#each visibleRows as { item, top } (item.source_ref)}
						<li
							class={cn(
								'absolute inset-x-0 top-0 flex h-8 items-center gap-3 px-3 text-sm',
								item.status === 'queued' &&
									'text-muted-foreground'
							)}
							style:transform="translateY({top}px)"
						>
							{#if item.status === 'downloading'}
								<Spinner class="size-3.5" />
							{:else if WorkshopDownloadsStore.isDone(item)}
								<CheckIcon
									class={cn(
										'size-3.5',
										item.status === 'up_to_date'
											? 'text-status-ok'
											: 'text-status-update'
									)}
								/>
							{:else if WorkshopDownloadsStore.isProblem(item)}
								<XIcon class="size-3.5 text-status-missing" />
							{:else}
								<span
									class="mx-0.5 size-2.5 rounded-full border-[1.5px] border-current"
								></span>
							{/if}
							<span
								class="min-w-0 flex-1 truncate"
								title={item.error}
							>
								{item.title}
							</span>
							<span
								class={cn(
									'shrink-0 text-right font-semibold tabular-nums',
									item.status === 'up_to_date' &&
										'text-status-ok',
									(item.status === 'installed' ||
										item.status === 'updated' ||
										item.status === 'downloading') &&
										'text-status-update',
									WorkshopDownloadsStore.isProblem(item) &&
										'text-status-missing'
								)}
							>
								{statusText(item)}
							</span>
						</li>
					{/each}
				</ul>
			{/if}
		</div>

		<Field.Field orientation="horizontal">
			<Checkbox
				id="downloads-only-problems"
				bind:checked={onlyProblems}
			/>
			<Field.Label for="downloads-only-problems" class="font-normal">
				{t('workshopDownloads.onlyProblems')}
			</Field.Label>
		</Field.Field>

		<Dialog.Footer class="sm:justify-between">
			{#if workshopDownloadsStore.isActive}
				{#if workshopDownloadsStore.canStop}
					<Button
						variant="destructive-outline"
						disabled={workshopDownloadsStore.isStopping}
						onclick={() => (isConfirmingStop = true)}
					>
						{t('workshopDownloads.stop')}
					</Button>
				{:else}
					<span></span>
				{/if}
				<Button
					variant="secondary"
					onclick={() => (workshopDownloadsStore.isOpen = false)}
				>
					{t('workshopDownloads.background')}
				</Button>
			{:else}
				<span></span>
				<Button onclick={() => workshopDownloadsStore.dismiss()}>
					{t('common.close')}
				</Button>
			{/if}
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root bind:open={isConfirmingStop}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title
				>{t('workshopDownloads.stopConfirm.title')}</AlertDialog.Title
			>
			<AlertDialog.Description>
				{t('workshopDownloads.stopConfirm.description', {
					count: workshopDownloadsStore.stoppable.length,
				})}
				{#if workshopDownloadsStore.pendingUpdates}
					{t('workshopDownloads.stopConfirm.updatesContinue', {
						count: workshopDownloadsStore.pendingUpdates,
					})}
				{/if}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={stop}>
				{t('workshopDownloads.stopConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
