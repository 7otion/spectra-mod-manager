<script lang="ts">
	import * as AlertDialog from '@/components/ui/alert-dialog';

	import { openUrl } from '@tauri-apps/plugin-opener';

	import { t } from '@/lib/i18n';
	import { sourceIcon } from '@/lib/mod-table/mod-source-icon.svelte';
	import { workshopClientUrl } from '@/lib/steam-links';
	import type { ModDependency } from '@/lib/models';

	type Props = {
		open: boolean;
		requirements: readonly ModDependency[];
		onconfirm: () => void;
	};

	let { open = $bindable(false), requirements, onconfirm }: Props = $props();
</script>

<AlertDialog.Root bind:open>
	<AlertDialog.Content class="max-w-md">
		<AlertDialog.Header>
			<AlertDialog.Title class="flex items-baseline gap-2">
				{t('library.subscribeConfirm.title')}
				<span class="font-mono text-sm font-normal text-pink/90">
					{requirements.length}
				</span>
			</AlertDialog.Title>
			<AlertDialog.Description class="text-foreground-2">
				{t('library.subscribeConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<ul
			class="max-h-[min(50vh,24rem)] divide-y divide-white/6 overflow-y-auto rounded-lg bg-card"
		>
			{#each requirements as requirement (requirement.required_ref)}
				<li
					class="flex min-h-9 items-center gap-2.5 px-3 py-1.5 text-sm"
				>
					<button
						type="button"
						class="shrink-0 cursor-pointer rounded-sm opacity-80 transition-opacity hover:opacity-100"
						title={t('modDetails.actions.openInSteam')}
						aria-label={t('modDetails.actions.openInSteam')}
						onclick={() =>
							openUrl(
								workshopClientUrl(requirement.required_ref)
							)}
					>
						{@render sourceIcon('steam', 16)}
					</button>
					<span
						class="min-w-0 flex-1 truncate font-medium text-foreground"
					>
						{requirement.required_title ??
							t('modDetails.dependencies.unknownTitle', {
								id: requirement.required_ref,
							})}
					</span>
					<span class="shrink-0 font-mono text-2xs text-foreground-4">
						{requirement.required_ref}
					</span>
				</li>
			{/each}
		</ul>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action onclick={onconfirm}>
				{t('library.subscribeConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
