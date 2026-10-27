<script lang="ts">
	import NameDialog from '@/components/name-dialog.svelte';

	import { t } from '@/lib/i18n';
	import type { Group, Separator, TagColor } from '@/lib/models';
	import { GroupsStore } from '@/lib/store';

	type Props = {
		open: boolean;
		group: Group;
		separator?: Separator | null;
	};

	let { open = $bindable(false), group, separator = null }: Props = $props();

	const groupsStore = GroupsStore.get();
</script>

<NameDialog
	bind:open
	id={separator ? 'edit-group-separator' : 'new-group-separator'}
	kind="separator"
	title={separator
		? t('loadOrder.separator.editTitle')
		: t('loadOrder.separator.title')}
	description={t('loadOrder.separator.description')}
	nameLabel={t('loadOrder.separator.label')}
	submitLabel={separator
		? t('loadOrder.separator.save')
		: t('loadOrder.separator.create')}
	isTaken={(title) =>
		groupsStore.isSeparatorTitleTaken(group, title, separator ?? undefined)}
	hasColor
	initialName={separator?.title ?? ''}
	initialColor={(separator?.background_color as TagColor | null) ?? 'ash'}
	oncreate={(title, color) =>
		separator
			? groupsStore.updateSeparator(separator, title, color)
			: groupsStore.createSeparator(group, title, color)}
/>
