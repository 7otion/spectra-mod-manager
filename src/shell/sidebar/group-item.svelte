<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import PencilIcon from '@lucide/svelte/icons/pencil';

	import ColorSubmenu from '@/components/color-submenu.svelte';
	import * as ContextMenu from '@/components/ui/context-menu';
	import { Input } from '@/components/ui/input';

	import { t } from '@/lib/i18n';
	import type { Group } from '@/lib/models';
	import { GroupsStore } from '@/lib/store';
	import { tagColor } from '@/lib/tag-swatches';
	import { cn, nameError } from '@/lib/utils';

	type Props = {
		group: Group;
		ondelete: () => void;
		onpickcolor: () => void;
	};

	let { group, ondelete, onpickcolor }: Props = $props();

	const groupsStore = GroupsStore.get();

	const isSelected = $derived(group === groupsStore.selected);
	const color = $derived(group.color);
	const memberCount = $derived(groupsStore.memberCount(group));
	const linkedCount = $derived(groupsStore.linkedProfiles(group).length);

	let isRenaming = $state(false);
	let name = $state('');
	let input = $state<HTMLInputElement | null>(null);

	const error = $derived(
		nameError('group', name, groupsStore.isNameTaken(name, group))
	);

	$effect(() => {
		input?.focus();
		input?.select();
	});

	function startRename(): void {
		name = group.name;
		isRenaming = true;
	}

	async function onkeydown(event: KeyboardEvent): Promise<void> {
		if (event.key === 'Escape') {
			event.stopPropagation();
			isRenaming = false;
		} else if (event.key === 'Enter' && !error) {
			isRenaming = false;
			if (name.trim() !== group.name)
				await groupsStore.rename(group, name);
		}
	}
</script>

<li>
	{#if isRenaming}
		<div class="flex flex-col gap-1 px-4 py-1">
			<Input
				bind:ref={input}
				bind:value={name}
				aria-label={t('groups.nameLabel')}
				aria-invalid={error !== null}
				class="h-row-compact"
				{onkeydown}
				onblur={() => (isRenaming = false)}
			/>
			{#if error}
				<p class="text-xs text-status-missing">{t(error)}</p>
			{/if}
		</div>
	{:else}
		<ContextMenu.Root>
			<ContextMenu.Trigger>
				{#snippet child({ props })}
					<button
						{...props}
						type="button"
						aria-current={isSelected}
						class={cn(
							'flex h-11 w-full items-center gap-2.5 px-4 text-left text-md text-foreground-2 hover:bg-hover',
							isSelected &&
								'bg-linear-to-r from-pink-soft to-transparent text-foreground'
						)}
						onclick={() => groupsStore.select(group)}
					>
						<span
							class={cn(
								'size-[7px] shrink-0 rotate-45',
								isSelected
									? 'shadow-[0_0_6px_rgba(255,77,148,0.6)]'
									: 'border border-muted-foreground'
							)}
							style:background-color={isSelected || color
								? tagColor(color ?? 'pink')
								: undefined}
							style:border-color={color
								? tagColor(color)
								: undefined}
						></span>
						<span class="flex min-w-0 flex-1 flex-col leading-snug">
							<span class="truncate">{group.name}</span>
							<span
								class="truncate text-xs text-muted-foreground"
							>
								{t('sidebar.groups.mods', {
									count: memberCount,
								})} ·
								{linkedCount
									? t('sidebar.groups.linked', {
											count: linkedCount,
										})
									: t('sidebar.groups.notLinked')}
							</span>
						</span>
					</button>
				{/snippet}
			</ContextMenu.Trigger>
			<ContextMenu.Content
				onCloseAutoFocus={(event) => event.preventDefault()}
			>
				<ContextMenu.Item onSelect={startRename}>
					<PencilIcon />
					{t('common.rename')}
				</ContextMenu.Item>
				<ContextMenu.Item onSelect={() => groupsStore.duplicate(group)}>
					<CopyIcon />
					{t('groups.duplicate')}
				</ContextMenu.Item>
				<ColorSubmenu
					{color}
					hasNone
					onpick={(picked) => groupsStore.recolor(group, picked)}
					oncustom={onpickcolor}
				/>
				<ContextMenu.Separator />
				<ContextMenu.Item variant="destructive" onSelect={ondelete}>
					{t('common.delete')}
				</ContextMenu.Item>
			</ContextMenu.Content>
		</ContextMenu.Root>
	{/if}
</li>
