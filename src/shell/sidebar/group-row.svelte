<script lang="ts">
	import { createSortable } from '@dnd-kit/svelte/sortable';
	import type { LucideIcon } from '@lucide/svelte';
	import GripVerticalIcon from '@lucide/svelte/icons/grip-vertical';
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import { Input } from '@/components/ui/input';
	import * as Tooltip from '@/components/ui/tooltip';

	import { t } from '@/lib/i18n';
	import type { Group } from '@/lib/models';
	import type { Selection } from '@/lib/selection.svelte';
	import { GroupsStore } from '@/lib/store';
	import { tagColor } from '@/lib/tag-swatches';
	import { cn, nameError } from '@/lib/utils';

	type Props = {
		group: Group;
		index: number;
		canDrag: boolean;
		selection: Selection<number>;
		ondelete: () => void;
	};

	let { group, index, canDrag, selection, ondelete }: Props = $props();

	const groupsStore = GroupsStore.get();

	const selected = $derived(selection.has(group.id));
	const memberCount = $derived(groupsStore.memberCount(group));
	const linkedCount = $derived(groupsStore.linkedProfiles(group).length);

	const sortable = createSortable({
		get id() {
			return group.id;
		},
		get index() {
			return index;
		},
		get disabled() {
			return !canDrag;
		},
	});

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

{#snippet action(
	label: string,
	Icon: LucideIcon,
	onclick: () => void,
	isDanger = false
)}
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}
				<Button
					{...props}
					variant="ghost"
					size="icon-sm"
					aria-label={label}
					class={cn(isDanger && 'text-status-missing')}
					{onclick}
				>
					<Icon />
				</Button>
			{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Content>{label}</Tooltip.Content>
	</Tooltip.Root>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<li
	{@attach sortable.attach}
	class={cn(
		'group relative grid min-h-12 grid-cols-[18px_16px_minmax(0,1fr)_64px_88px] items-center gap-x-3 rounded-md px-3 transition-colors duration-120 hover:bg-fill-1',
		selected && 'bg-pink-tint hover:bg-pink-tint-2',
		sortable.isDragging && 'bg-surface-1'
	)}
	onclick={(event) => selection.select(group.id, event)}
>
	<Checkbox
		checked={selected}
		aria-label={t('common.selectItem', { name: group.name })}
		onclick={(event) => event.stopPropagation()}
		onCheckedChange={() => selection.toggle(group.id)}
	/>
	<span
		{@attach sortable.attachHandle}
		class={cn(
			'grid place-items-center text-foreground-4 group-hover:text-muted-foreground',
			canDrag ? 'cursor-grab' : 'invisible'
		)}
	>
		<GripVerticalIcon class="size-4" />
	</span>

	<span class="flex min-w-0 items-center gap-2">
		<span
			class="size-2 shrink-0 rounded-full"
			style:background-color={tagColor(group.color)}
		></span>
		{#if isRenaming}
			<span class="flex flex-col gap-1 py-1">
				<Input
					bind:ref={input}
					bind:value={name}
					aria-label={t('groups.nameLabel')}
					aria-invalid={error !== null}
					class="h-7 w-64 font-semibold"
					onclick={(event) => event.stopPropagation()}
					{onkeydown}
					onblur={() => (isRenaming = false)}
				/>
				{#if error}
					<span class="text-xs text-status-missing">{t(error)}</span>
				{/if}
			</span>
		{:else}
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<span class="truncate font-semibold" ondblclick={startRename}>
				{group.name}
			</span>
		{/if}
	</span>

	<span class="text-center font-mono text-sm text-foreground-2">
		{memberCount}
	</span>
	<span
		class={cn(
			'text-right font-mono text-sm',
			linkedCount ? 'text-foreground-2' : 'text-muted-foreground'
		)}
	>
		{linkedCount || '—'}
	</span>

	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<span
		class="absolute inset-y-1.5 right-2 flex items-center gap-0.5 rounded-md bg-surface-1 px-1 opacity-0 shadow-pop transition-opacity duration-120 group-hover:opacity-100"
		onclick={(event) => event.stopPropagation()}
	>
		{@render action(t('common.rename'), PencilIcon, startRename)}
		{@render action(t('common.deleteEllipsis'), Trash2Icon, ondelete, true)}
	</span>
</li>
