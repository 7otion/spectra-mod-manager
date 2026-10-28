<script lang="ts">
	import NameDialog from '@/components/name-dialog.svelte';

	import { t } from '@/lib/i18n';
	import type { Group, Separator, TagColor } from '@/lib/models';
	import { GroupsStore, LoadOrderStore } from '@/lib/store';

	type Props = {
		open: boolean;
		group?: Group;
		separator?: Separator | null;
	};

	let { open = $bindable(false), group, separator = null }: Props = $props();

	const groupsStore = GroupsStore.get();
	const loadOrderStore = LoadOrderStore.get();

	const id = $derived(
		`${separator ? 'edit' : 'new'}-${group ? 'group-' : ''}separator`
	);

	function isTaken(title: string): boolean {
		const except = separator ?? undefined;
		if (group)
			return groupsStore.isSeparatorTitleTaken(group, title, except);
		return loadOrderStore.isSeparatorTitleTaken(title, except);
	}

	function submit(title: string, color: TagColor): Promise<void> {
		if (separator && group)
			return groupsStore.updateSeparator(separator, title, color);
		if (separator)
			return loadOrderStore.updateSeparator(separator, title, color);
		if (group) return groupsStore.createSeparator(group, title, color);
		return loadOrderStore.createSeparator(title, color);
	}
</script>

<NameDialog
	bind:open
	{id}
	kind="separator"
	title={separator
		? t('loadOrder.separator.editTitle')
		: t('loadOrder.separator.title')}
	description={t('loadOrder.separator.description')}
	nameLabel={t('loadOrder.separator.label')}
	submitLabel={separator
		? t('loadOrder.separator.save')
		: t('loadOrder.separator.create')}
	{isTaken}
	hasColor
	initialName={separator?.title ?? ''}
	initialColor={separator?.background_color ?? 'ash'}
	onsubmit={submit}
/>
