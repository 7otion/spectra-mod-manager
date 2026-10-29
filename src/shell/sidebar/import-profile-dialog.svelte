<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import { untrack } from 'svelte';
	import ClipboardPasteIcon from '@lucide/svelte/icons/clipboard-paste';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import StepIndicator from '@/components/step-indicator.svelte';
	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import * as Dialog from '@/components/ui/dialog';
	import * as Field from '@/components/ui/field';
	import { Input } from '@/components/ui/input';
	import { Spinner } from '@/components/ui/spinner';
	import * as ToggleGroup from '@/components/ui/toggle-group';

	import { t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import { AppStore, GamesStore, ProfilesStore } from '@/lib/store';
	import { nameError } from '@/lib/utils';

	import {
		ProfileImport,
		type GroupMode,
		type ProfileImportStep,
		type SharedModRow,
	} from './profile-import.svelte';

	const STEPS: ProfileImportStep[] = [
		'source',
		'preview',
		'importing',
		'summary',
	];
	const STEP_KEYS: Record<ProfileImportStep, MessageKey> = {
		source: 'profiles.import.steps.source',
		preview: 'profiles.import.steps.preview',
		importing: 'profiles.import.steps.import',
		summary: 'profiles.import.steps.summary',
	};
	const GROUP_MODES: GroupMode[] = ['recreate', 'flatten'];

	const appStore = AppStore.get();
	const gamesStore = GamesStore.get();
	const profilesStore = ProfilesStore.get();
	const importer = new ProfileImport();

	const isOpen = $derived(appStore.isImportingProfile);
	const stepIndex = $derived(STEPS.indexOf(importer.step));
	const stepLabels = $derived(STEPS.map((step) => t(STEP_KEYS[step])));
	const fileFilter = $derived(t('profiles.share.fileFilter'));
	const error = $derived(
		nameError(
			'profile',
			importer.name,
			profilesStore.isNameTaken(importer.name)
		)
	);
	const steamRows = $derived(importer.rowsWith('steam'));
	const nexusRows = $derived(importer.rowsWith('nexus'));
	const localRows = $derived(importer.rowsWith('local'));
	const summary = $derived(importer.summary);

	$effect(() => {
		const path = appStore.sharedProfilePath;
		if (!isOpen || !path) return;
		appStore.sharedProfilePath = null;
		untrack(() => void importer.loadFile(path));
	});

	function close(): void {
		if (importer.step === 'importing') return;
		appStore.isImportingProfile = false;
		importer.reset();
	}
</script>

{#snippet item(labelKey: MessageKey, value: number)}
	<div
		class="flex h-9 items-center gap-3 border-b px-3 text-md last:border-b-0"
	>
		<span class="flex-1">{t(labelKey)}</span>
		<span class="font-mono text-sm text-foreground-2">{value}</span>
	</div>
{/snippet}

{#snippet modList(rows: SharedModRow[])}
	<ul class="max-h-40 overflow-y-auto rounded-lg bg-card">
		{#each rows as row (`${row.shared.source}:${row.shared.source_ref}`)}
			{@const url = importer.pageUrlOf(row.shared)}
			<li
				class="flex h-8 items-center gap-3 border-b px-3 text-sm last:border-b-0"
			>
				<span class="min-w-0 flex-1 truncate">
					{row.shared.custom_title ?? row.shared.title}
				</span>
				{#if url}
					<Button
						variant="ghost"
						size="xs"
						class="-me-2"
						onclick={() => openUrl(url)}
					>
						<ExternalLinkIcon />
						{t('profiles.import.openPage')}
					</Button>
				{/if}
			</li>
		{/each}
	</ul>
{/snippet}

<Dialog.Root
	open={isOpen}
	onOpenChange={(open) => {
		if (!open) close();
	}}
>
	<Dialog.Content class="gap-5 sm:max-w-[640px]">
		<Dialog.Header>
			<StepIndicator labels={stepLabels} current={stepIndex} />
			<Dialog.Title>
				{importer.step === 'summary'
					? t('profiles.import.done')
					: t('profiles.import.title')}
			</Dialog.Title>
			<Dialog.Description>
				{t('profiles.import.forGame', {
					game: gamesStore.current!.title,
				})}
			</Dialog.Description>
		</Dialog.Header>

		{#if importer.step === 'source'}
			<div class="flex flex-col gap-3">
				{#if importer.isLoading}
					<p
						class="flex items-center gap-2 text-md text-muted-foreground"
					>
						<Spinner />
						{t('profiles.import.loading')}
					</p>
				{:else}
					<p class="text-md text-muted-foreground">
						{t('profiles.import.sourceHint')}
					</p>
				{/if}
				{#if importer.error}
					<p class="text-sm text-status-missing">
						{t(`profiles.import.errors.${importer.error}`)}
					</p>
				{/if}
			</div>
			<Dialog.Footer>
				<Button
					variant="secondary"
					disabled={importer.isLoading}
					onclick={() => importer.paste()}
				>
					<ClipboardPasteIcon />
					{t('profiles.import.paste')}
				</Button>
				<Button
					disabled={importer.isLoading}
					onclick={() => importer.pickFile(fileFilter)}
				>
					<FolderOpenIcon />
					{t('profiles.import.chooseFile')}
				</Button>
			</Dialog.Footer>
		{:else if importer.step === 'preview' && importer.shared}
			<div class="flex flex-col gap-4">
				{#if importer.error}
					<p class="text-sm text-status-missing">
						{t(`profiles.import.errors.${importer.error}`)}
					</p>
				{/if}
				{#if importer.isOtherGame}
					<p
						class="flex items-start gap-2 text-sm text-status-missing"
					>
						<TriangleAlertIcon class="mt-0.5 size-4 shrink-0" />
						{t('profiles.import.otherGame', {
							game: importer.gameTitle,
						})}
					</p>
				{/if}

				<Field.Field>
					<Field.Label for="import-profile-name">
						{t('profiles.import.name')}
					</Field.Label>
					<Input
						id="import-profile-name"
						bind:value={importer.name}
						aria-invalid={error !== null}
					/>
					{#if error}
						<Field.Error>{t(error)}</Field.Error>
					{/if}
				</Field.Field>

				<div class="rounded-lg bg-card">
					<div class="border-b px-3 py-2 text-sm font-semibold">
						{t('profiles.import.whatToImport')}
					</div>
					{@render item(
						'profiles.import.items.inLibrary',
						importer.rowsWith('inLibrary').length
					)}
					{#if steamRows.length}
						{@render item(
							'profiles.import.items.steam',
							steamRows.length
						)}
					{/if}
					{#if nexusRows.length}
						{@render item(
							'profiles.import.items.nexus',
							nexusRows.length
						)}
					{/if}
					{#if localRows.length}
						{@render item(
							'profiles.import.items.local',
							localRows.length
						)}
					{/if}
					{@render item(
						'profiles.import.items.separators',
						importer.separatorCount
					)}
					{#if importer.groupCount}
						{@render item(
							'profiles.import.items.groups',
							importer.groupCount
						)}
					{/if}
				</div>

				{#if steamRows.length}
					<Field.Field orientation="horizontal">
						<Checkbox
							id="import-subscribe"
							bind:checked={importer.isSubscribing}
						/>
						<Field.Content>
							<Field.Label for="import-subscribe">
								{t('profiles.import.subscribe', {
									count: steamRows.length,
								})}
							</Field.Label>
							<Field.Description>
								{t('profiles.import.subscribeHint')}
							</Field.Description>
						</Field.Content>
					</Field.Field>
				{/if}

				{#if nexusRows.length}
					<div class="flex flex-col gap-1.5">
						<p class="text-sm font-semibold">
							{t('profiles.import.nexusTitle')}
						</p>
						<p class="text-sm text-muted-foreground">
							{t('profiles.import.nexusHint')}
						</p>
						{@render modList(nexusRows)}
					</div>
				{/if}

				{#if localRows.length}
					<div class="flex flex-col gap-1.5">
						<p class="text-sm font-semibold">
							{t('profiles.import.localTitle')}
						</p>
						<p class="text-sm text-muted-foreground">
							{t('profiles.import.localHint')}
						</p>
						{@render modList(localRows)}
					</div>
				{/if}

				{#if importer.groupCount}
					<div class="flex flex-col gap-2">
						<span class="text-sm font-semibold">
							{t('profiles.import.groups')}
						</span>
						<ToggleGroup.Root
							type="single"
							aria-label={t('profiles.import.groups')}
							bind:value={
								() => importer.groupMode,
								(value) =>
									value &&
									(importer.groupMode = value as GroupMode)
							}
						>
							{#each GROUP_MODES as mode (mode)}
								<ToggleGroup.Item value={mode} class="h-8">
									{t(`profiles.import.groupModes.${mode}`)}
								</ToggleGroup.Item>
							{/each}
						</ToggleGroup.Root>
						<p class="text-sm text-muted-foreground">
							{t(
								`profiles.import.groupModeHints.${importer.groupMode}`
							)}
						</p>
					</div>
				{/if}

				{#if importer.hasTitles}
					<Field.Field orientation="horizontal">
						<Checkbox
							id="import-titles"
							bind:checked={importer.isApplyingTitles}
						/>
						<Field.Content>
							<Field.Label for="import-titles">
								{t('profiles.import.titles')}
							</Field.Label>
							<Field.Description>
								{t('profiles.import.titlesHint')}
							</Field.Description>
						</Field.Content>
					</Field.Field>
				{/if}

				<Field.Field orientation="horizontal">
					<Checkbox
						id="import-make-active"
						bind:checked={importer.isMakingActive}
					/>
					<Field.Label for="import-make-active">
						{t('profiles.new.makeActive')}
					</Field.Label>
				</Field.Field>
			</div>
			<Dialog.Footer>
				<Button variant="secondary" onclick={close}>
					{t('common.cancel')}
				</Button>
				<Button
					variant="secondary"
					disabled={importer.isLoading}
					onclick={() => importer.pickFile(fileFilter)}
				>
					<FolderOpenIcon />
					{t('profiles.import.otherFile')}
				</Button>
				<Button
					disabled={error !== null || importer.isOtherGame}
					onclick={() => importer.run()}
				>
					{t('profiles.import.confirm')}
				</Button>
			</Dialog.Footer>
		{:else if importer.step === 'importing'}
			<p class="flex items-center gap-2 py-2 text-md">
				<Spinner />
				{t('profiles.import.importing')}
			</p>
		{:else if importer.step === 'summary' && summary}
			<div class="flex flex-col gap-4">
				<ul class="flex flex-col gap-1 text-md">
					<li>
						{t('profiles.import.summaryItems.created', {
							name: summary.name,
						})}
					</li>
					<li>
						{t('profiles.import.summaryItems.mods', {
							count: summary.mods,
						})}
					</li>
					{#if summary.groups}
						<li>
							{t('profiles.import.summaryItems.groups', {
								count: summary.groups,
							})}
						</li>
					{/if}
					{#if summary.subscribed}
						<li>
							{t('profiles.import.summaryItems.subscribed', {
								count: summary.subscribed,
							})}
						</li>
					{/if}
				</ul>
				{#if summary.skipped.length}
					<div class="flex flex-col gap-1.5">
						<p class="text-sm font-semibold">
							{t('profiles.import.skippedTitle')}
						</p>
						<p class="text-sm text-muted-foreground">
							{t('profiles.import.skippedHint')}
						</p>
						{@render modList(summary.skipped)}
					</div>
				{/if}
			</div>
			<Dialog.Footer>
				<Button onclick={close}>{t('common.done')}</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
