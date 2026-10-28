<script lang="ts">
	import NameDialog from '@/components/name-dialog.svelte';

	import { t } from '@/lib/i18n';
	import type { Group } from '@/lib/models';
	import { GroupsStore } from '@/lib/store';

	let { group = $bindable(null) }: { group: Group | null } = $props();

	const groupsStore = GroupsStore.get();

	async function rename(name: string): Promise<void> {
		const target = group!;
		if (name.trim() !== target.name) await groupsStore.rename(target, name);
	}
</script>

<NameDialog
	bind:open={
		() => group !== null,
		(isOpen) => {
			if (!isOpen) group = null;
		}
	}
	id="rename-group"
	kind="group"
	title={t('groups.rename.title')}
	nameLabel={t('groups.nameLabel')}
	submitLabel={t('groups.rename.save')}
	isTaken={(name) => groupsStore.isNameTaken(name, group ?? undefined)}
	initialName={group?.name ?? ''}
	onsubmit={rename}
/>
