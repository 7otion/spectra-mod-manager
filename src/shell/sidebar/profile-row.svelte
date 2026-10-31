<script lang="ts">
	import { createSortable } from '@dnd-kit/svelte/sortable';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import CopyIcon from '@lucide/svelte/icons/copy';
	import GripVerticalIcon from '@lucide/svelte/icons/grip-vertical';
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import Share2Icon from '@lucide/svelte/icons/share-2';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import { diamond } from '@/components/markers.svelte';
	import IconAction from '@/components/icon-action.svelte';
	import { Badge } from '@/components/ui/badge';
	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import { Input } from '@/components/ui/input';
	import * as Tooltip from '@/components/ui/tooltip';

	import { formatDate, t } from '@/lib/i18n';
	import type { Profile } from '@/lib/models';
	import type { Selection } from '@/lib/selection.svelte';
	import { LibraryStore, ProfilesStore } from '@/lib/store';
	import { cn, nameError } from '@/lib/utils';

	type Props = {
		profile: Profile;
		index: number;
		canDrag: boolean;
		selection: Selection<number>;
		onshare: () => void;
		ondelete: () => void;
	};

	let { profile, index, canDrag, selection, onshare, ondelete }: Props =
		$props();

	const libraryStore = LibraryStore.get();
	const profilesStore = ProfilesStore.get();

	const isActive = $derived(profile === profilesStore.active);
	const isSelected = $derived(selection.has(profile.id));
	const contents = $derived(libraryStore.contentsOf(profile));

	const sortable = createSortable({
		get id() {
			return profile.id;
		},
		get index() {
			return index;
		},
		get disabled() {
			return !canDrag;
		},
	});

	const description = $derived.by(() => {
		if (contents.mods === 0) return t('profiles.row.empty');
		if (contents.enabledMods < contents.mods)
			return t('profiles.row.off', {
				count: contents.mods - contents.enabledMods,
			});
		return '';
	});

	let isRenaming = $state(false);
	let name = $state('');
	let input = $state<HTMLInputElement | null>(null);

	const error = $derived(
		nameError('profile', name, profilesStore.isNameTaken(name, profile))
	);

	$effect(() => {
		input?.focus();
		input?.select();
	});

	function startRename(): void {
		name = profile.name;
		isRenaming = true;
	}

	async function onkeydown(event: KeyboardEvent): Promise<void> {
		if (event.key === 'Escape') {
			event.stopPropagation();
			isRenaming = false;
		} else if (event.key === 'Enter' && !error) {
			isRenaming = false;
			if (name.trim() !== profile.name)
				await profilesStore.rename(profile, name);
		}
	}

	function activate(): void {
		profilesStore.activate(profile);
	}

	function clone(): void {
		profilesStore.clone(profile);
	}

	function created(date: Date): string {
		const today = new Date();
		if (date.toDateString() === today.toDateString())
			return t('profiles.row.today');
		return formatDate(date);
	}
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<li
	{@attach sortable.attach}
	class={cn(
		'group relative grid min-h-12 grid-cols-[18px_16px_minmax(0,1fr)_64px_64px_64px_104px_88px] items-center gap-x-3 rounded-md px-3 transition-colors duration-120 hover:bg-fill-1',
		isSelected && 'bg-pink-tint hover:bg-pink-tint-2',
		sortable.isDragging && 'bg-surface-1'
	)}
	onclick={(event) => selection.select(profile.id, event)}
>
	<Checkbox
		checked={isSelected}
		aria-label={t('common.selectItem', { name: profile.name })}
		onclick={(event) => event.stopPropagation()}
		onCheckedChange={() => selection.toggle(profile.id)}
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
		{@render diamond(isActive)}
		{#if isRenaming}
			<span class="flex flex-col gap-1 py-1">
				<Input
					bind:ref={input}
					bind:value={name}
					aria-label={t('profiles.nameLabel')}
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
			<span class="flex min-w-0 flex-col leading-tight">
				<!-- svelte-ignore a11y_no_static_element_interactions -->
				<span class="truncate font-semibold" ondblclick={startRename}>
					{profile.name}
				</span>
				{#if description}
					<span class="truncate text-sm text-muted-foreground">
						{description}
					</span>
				{/if}
			</span>
			{#if isActive}
				<Badge variant="secondary">{t('profiles.row.active')}</Badge>
			{/if}
		{/if}
	</span>

	<span class="text-center font-mono text-sm text-foreground-2">
		{contents.mods}
	</span>
	<span class="text-center font-mono text-sm text-foreground-2">
		{contents.enabledMods}
	</span>
	<span
		class={cn(
			'text-right font-mono text-sm',
			contents.groups ? 'text-foreground-2' : 'text-muted-foreground'
		)}
	>
		{contents.groups || '—'}
	</span>
	<span class="text-sm text-muted-foreground">
		{profile.last_used_at
			? formatDate(profile.last_used_at, 'ago')
			: t('profiles.row.never')}
	</span>
	<span class="text-right text-sm text-muted-foreground">
		{created(profile.created_at)}
	</span>

	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<span
		class="absolute inset-y-1.5 right-2 flex items-center gap-0.5 rounded-md bg-surface-1 px-1 opacity-0 shadow-pop transition-opacity duration-120 group-hover:opacity-100"
		onclick={(event) => event.stopPropagation()}
	>
		{#if !isActive}
			<IconAction
				label={t('profiles.row.makeActive')}
				icon={CircleCheckIcon}
				onclick={activate}
			/>
		{/if}
		<IconAction
			label={t('common.rename')}
			icon={PencilIcon}
			onclick={startRename}
		/>
		<IconAction label={t('common.clone')} icon={CopyIcon} onclick={clone} />
		<IconAction
			label={t('profiles.share.action')}
			icon={Share2Icon}
			onclick={onshare}
		/>
		{#if isActive}
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<span {...props}>
							<Button
								variant="ghost"
								size="icon-sm"
								aria-label={t('common.delete')}
								disabled
							>
								<Trash2Icon />
							</Button>
						</span>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>
					{t('profiles.row.deleteActive')}
				</Tooltip.Content>
			</Tooltip.Root>
		{:else}
			<IconAction
				label={t('common.delete')}
				icon={Trash2Icon}
				onclick={ondelete}
				isDanger
			/>
		{/if}
	</span>
</li>
