<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import ArrowUpDownIcon from '@lucide/svelte/icons/arrow-up-down';
	import CheckIcon from '@lucide/svelte/icons/check';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import UnlinkIcon from '@lucide/svelte/icons/unlink';
	import XIcon from '@lucide/svelte/icons/x';

	import * as Tooltip from '@/components/ui/tooltip';

	import { t } from '@/lib/i18n';
	import type { Save } from '@/lib/models';
	import { SavesStore } from '@/lib/store';

	type Props = {
		save: Save;
	};

	type Issue = { icon: LucideIcon; color: string; label: string };

	let { save }: Props = $props();

	const savesStore = SavesStore.get();

	const issues = $derived.by((): Issue[] => {
		const compatibility = savesStore.compatibilityOf(save);
		if (!compatibility)
			return [
				{
					icon: XIcon,
					color: 'var(--quiet-1)',
					label: t('saves.compat.none'),
				},
			];
		const issues: Issue[] = [];
		if (compatibility.missing.length)
			issues.push({
				icon: UnlinkIcon,
				color: 'var(--st-missing)',
				label: t('saves.issues.missing', {
					count: compatibility.missing.length,
				}),
			});
		if (compatibility.extra.length)
			issues.push({
				icon: PlusIcon,
				color: 'var(--st-update)',
				label: t('saves.issues.extra', {
					count: compatibility.extra.length,
				}),
			});
		if (compatibility.moved.length)
			issues.push({
				icon: ArrowUpDownIcon,
				color: 'var(--st-lose)',
				label: t('saves.issues.moved', {
					count: compatibility.moved.length,
				}),
			});
		const version = save.details?.game_version;
		if (
			version &&
			savesStore.gameVersion &&
			version !== savesStore.gameVersion
		)
			issues.push({
				icon: TriangleAlertIcon,
				color: 'var(--st-warn)',
				label: t('saves.issues.version', { version }),
			});
		if (!issues.length)
			issues.push({
				icon: CheckIcon,
				color: 'var(--st-ok)',
				label: t('saves.compat.ok'),
			});
		return issues;
	});
</script>

<span class="flex items-center justify-end gap-[3px]">
	{#each issues as issue (issue.label)}
		<Tooltip.Root>
			<Tooltip.Trigger>
				{#snippet child({ props })}
					<span
						{...props}
						aria-label={issue.label}
						style:--c={issue.color}
						class="inline-grid size-5 place-items-center rounded-[5px] bg-(--c)/15 text-(--c)"
					>
						<issue.icon class="size-[13px]" />
					</span>
				{/snippet}
			</Tooltip.Trigger>
			<Tooltip.Content>{issue.label}</Tooltip.Content>
		</Tooltip.Root>
	{/each}
</span>
