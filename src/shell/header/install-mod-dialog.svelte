<script lang="ts">
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';
	import ArchiveIcon from '@lucide/svelte/icons/archive';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import FileIcon from '@lucide/svelte/icons/file';
	import PackageIcon from '@lucide/svelte/icons/package';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import UploadIcon from '@lucide/svelte/icons/upload';

	import StepIndicator from '@/components/step-indicator.svelte';
	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import * as Dialog from '@/components/ui/dialog';
	import * as Field from '@/components/ui/field';
	import { Input } from '@/components/ui/input';
	import { Progress } from '@/components/ui/progress';
	import * as RadioGroup from '@/components/ui/radio-group';
	import { Spinner } from '@/components/ui/spinner';

	import { formatSize, t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import Message from '@/lib/i18n/message.svelte';
	import {
		type InstallProgress,
		listenToInstallProgress,
	} from '@/lib/install-progress';
	import { subscribeWhileAlive } from '@/lib/listen.svelte';
	import { SHARED_PROFILE_EXTENSION } from '@/lib/shared-profile';
	import {
		AppStore,
		GamesStore,
		NexusDownloadsStore,
		ProfilesStore,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	import {
		ModInstall,
		type Candidate,
		type Fact,
	} from './mod-install.svelte';

	type ProgressState = 'done' | 'active' | 'pending';

	const STEPS = ['pick', 'choose', 'install'] as const;
	const PROGRESS_STEPS: InstallProgress['step'][] = [
		'unpacking',
		'copying',
		'checking',
		'adding',
	];
	const FACT_LABELS: Record<string, MessageKey> = {
		identifiedBy: 'library.installMod.facts.identifiedBy',
		role: 'library.installMod.facts.role',
	};
	const FACT_VALUES: Record<string, MessageKey> = {
		'role.main': 'library.installMod.values.main',
		'role.patch': 'library.installMod.values.patch',
		'role.alternative': 'library.installMod.values.alternative',
	};

	const appStore = AppStore.get();
	const gamesStore = GamesStore.get();
	const nexusDownloadsStore = NexusDownloadsStore.get();
	const profilesStore = ProfilesStore.get();
	const install = new ModInstall();

	let isDragOver = $state(false);
	let addToProfile = $state(false);

	const isOpen = $derived(appStore.isInstallingMod);
	const gameTitle = $derived(gamesStore.current!.title);
	const stepLabels = $derived(
		STEPS.map((step) => t(`library.installMod.steps.${step}`))
	);
	const stepIndex = $derived.by(() => {
		switch (install.step) {
			case 'pick':
				return 0;
			case 'choose':
				return 1;
			default:
				return 2;
		}
	});
	const progressSteps = $derived.by(() => {
		const current = install.progress;
		const isArchive = install.inspection?.source.kind === 'archive';
		const steps = PROGRESS_STEPS.filter((step) =>
			isArchive ? step !== 'copying' : step !== 'unpacking'
		);
		const currentIndex = current ? steps.indexOf(current.step) : -1;
		return steps.map((step, index) => ({
			step,
			state: progressState(index, currentIndex),
		}));
	});
	const overallProgress = $derived.by(() => {
		const current = install.progress;
		if (!current) return 0;
		return ((current.index + withinStep(current)) / current.total) * 100;
	});

	listenToInstallProgress((progress) => (install.progress = progress));

	$effect(() => {
		if (!isOpen) return;
		untrack(() => void install.loadInputs());
	});

	$effect(() => {
		const paths = appStore.installPaths;
		if (!isOpen || !paths.length) return;
		appStore.installPaths = [];
		untrack(() => void start(paths));
	});

	subscribeWhileAlive(() =>
		getCurrentWebview().onDragDropEvent((event) => {
			if (
				event.payload.type === 'enter' ||
				event.payload.type === 'over'
			) {
				isDragOver = true;
				return;
			}
			isDragOver = false;
			if (event.payload.type !== 'drop') return;
			const shared = event.payload.paths.find((dropped) =>
				dropped.toLowerCase().endsWith(`.${SHARED_PROFILE_EXTENSION}`)
			);
			if (shared) {
				appStore.openImportProfile(shared);
				return;
			}
			if (install.step === 'installing' || install.isInspecting) return;
			void drop(event.payload.paths);
		})
	);

	async function drop(dropped: string[]): Promise<void> {
		await install.loadInputs();
		const paths = dropped.filter((path) => install.isSupported(path));
		if (paths.length) {
			appStore.openInstallMod(paths);
			return;
		}
		if (dropped.length)
			toast.warning(
				t('library.installMod.unsupportedDrop', {
					formats: install.accepted
						.map((extension) => `.${extension}`)
						.join(', '),
				})
			);
	}

	async function start(paths: readonly string[]): Promise<void> {
		if (!install.inputs) await install.loadInputs();
		install.enqueue(paths);
		await next();
	}

	async function next(): Promise<void> {
		const path = install.dequeue();
		if (path) finish(await install.inspect(path));
		else complete();
	}

	async function pick(): Promise<void> {
		const paths = await install.pickFiles();
		if (paths.length) await start(paths);
	}

	function skipSource(): void {
		install.changeSource();
		if (install.isMidBatch) void next();
	}

	function afterSkip(count: number): void {
		if (count) finish(count);
		else if (
			!install.currentDuplicate &&
			!install.selectedCandidates.length &&
			install.isMidBatch
		)
			skipSource();
	}

	function close(): void {
		if (install.step === 'installing') void install.cancel();
		appStore.isInstallingMod = false;
		install.reset();
		addToProfile = false;
	}

	function finish(count: number): void {
		if (!count) return;
		void nexusDownloadsStore.linkInstalled(
			install.inspection?.source.path ?? null,
			install.installedFolders
		);
		void next();
	}

	function complete(): void {
		const count = install.installedCount;
		appStore.isInstallingMod = false;
		install.reset();
		addToProfile = false;
		if (count) toast.success(t('library.installMod.installed', { count }));
	}

	function factLabel(fact: Fact): string {
		const key = FACT_LABELS[fact.label];
		return key ? t(key) : fact.label;
	}

	function factValue(fact: Fact): string {
		const key = FACT_VALUES[`${fact.label}.${fact.value}`];
		return key ? t(key) : fact.value;
	}

	function factsOf(candidate: Candidate): Fact[] {
		return [candidate.identity, ...candidate.facts];
	}

	function candidateClass(candidate: Candidate): string {
		return cn(
			'flex cursor-pointer items-start gap-3.5 rounded-lg px-4 py-3 text-left transition-colors',
			install.isSelected(candidate)
				? 'bg-fill-2'
				: 'bg-tone-1 hover:bg-fill-1',
			candidate.problem !== null && 'cursor-not-allowed opacity-60'
		);
	}

	function pickSingle(id: string): void {
		const picked = install.candidates.find(
			(candidate) => candidate.id === id
		);
		if (picked) install.toggle(picked);
	}

	function progressState(index: number, currentIndex: number): ProgressState {
		if (index < currentIndex) return 'done';
		if (index === currentIndex) return 'active';
		return 'pending';
	}

	function withinStep(progress: InstallProgress): number {
		if (progress.total_bytes) return progress.done / progress.total_bytes;
		return progress.step === 'adding' ? 1 : 0.5;
	}

	function progressText(
		step: InstallProgress['step'],
		state: ProgressState
	): string {
		const current = install.progress;
		if (state === 'done')
			return t(`library.installMod.progress.${step}Done`);
		if (
			state === 'active' &&
			current &&
			current.total_bytes > 0 &&
			(step === 'unpacking' || step === 'copying')
		)
			return t(`library.installMod.progress.${step}Bytes`, {
				done: formatSize(current.done),
				total: formatSize(current.total_bytes),
			});
		return t(`library.installMod.progress.${step}`);
	}
</script>

<Dialog.Root
	open={isOpen}
	onOpenChange={(open) => {
		if (!open) close();
	}}
>
	<Dialog.Content class="gap-5 sm:max-w-[640px]">
		<Dialog.Header>
			{#if install.step !== 'installing'}
				<StepIndicator labels={stepLabels} current={stepIndex} />
			{/if}
			<Dialog.Title>
				{#if install.step === 'installing'}
					{t('library.installMod.installingTitle', {
						count: install.selectedCandidates.length,
						name: install.onlySelected?.name ?? install.name,
					})}
				{:else}
					{t('library.installMod.title')}
				{/if}
			</Dialog.Title>
			<Dialog.Description>
				{#if install.step === 'installing' && install.progress}
					{t('library.installMod.installingOf', {
						name: install.progress.name,
						index: install.progress.index + 1,
						total: install.progress.total,
					})}
				{:else}
					{t('library.installMod.forGame', { game: gameTitle })}
				{/if}
			</Dialog.Description>
		</Dialog.Header>

		{#if install.step === 'pick'}
			<button
				type="button"
				class={cn(
					'flex cursor-pointer flex-col items-center gap-2 rounded-xl border border-dashed px-8 py-12 text-center transition-colors',
					isDragOver
						? 'border-pink bg-pink/10'
						: 'border-line-2 bg-tone-1 hover:bg-fill-1'
				)}
				disabled={install.isInspecting}
				onclick={pick}
			>
				{#if install.isInspecting}
					<Spinner class="size-6" />
				{:else}
					<UploadIcon class="size-8 text-muted-foreground" />
				{/if}
				<b class="text-lg font-semibold"
					>{t('library.installMod.dropHere')}</b
				>
				<span class="text-md text-muted-foreground">
					{t('library.installMod.orChoose')}
				</span>
			</button>
			<p
				class="flex flex-wrap items-center gap-2 text-md text-muted-foreground"
			>
				{t('library.installMod.accepted')}
				{#each install.accepted as extension (extension)}
					<span
						class="rounded-md bg-fill-1 px-2 py-1 font-mono text-sm"
					>
						.{extension}
					</span>
				{/each}
			</p>
			<Button
				variant="secondary"
				size="lg"
				class="self-start"
				disabled={install.isInspecting}
				onclick={pick}
			>
				<FileIcon />
				{t('library.installMod.chooseFile')}
			</Button>
			{#if install.error}
				<Field.Error>{install.error}</Field.Error>
			{/if}
			<p class="text-md text-muted-foreground">
				{t('library.installMod.note')}
			</p>
			<Dialog.Footer>
				<Button variant="ghost" onclick={close}
					>{t('common.cancel')}</Button
				>
			</Dialog.Footer>
		{:else if install.step === 'choose'}
			{@const inspection = install.inspection!}
			<div class="flex items-center gap-3 rounded-lg bg-tone-1 px-4 py-3">
				{#if inspection.source.kind === 'archive'}
					<ArchiveIcon
						class="size-6 shrink-0 text-muted-foreground"
					/>
				{:else}
					<FileIcon class="size-6 shrink-0 text-muted-foreground" />
				{/if}
				<span class="flex min-w-0 flex-1 flex-col leading-snug">
					<b class="truncate text-md font-semibold"
						>{inspection.source.name}</b
					>
					<span class="truncate text-md text-muted-foreground">
						{t('library.installMod.sourceMeta', {
							size: formatSize(inspection.source.size_bytes),
							folder: inspection.source.folder ?? '',
						})}
					</span>
				</span>
				<Button
					variant="ghost"
					size="sm"
					onclick={() => install.changeSource()}
				>
					{t('common.change')}
				</Button>
			</div>

			<p class="flex items-center gap-2 text-md text-muted-foreground">
				<CircleCheckIcon class="size-4 text-status-ok" />
				<span>
					{#if install.isSingle}
						<Message
							key="library.installMod.foundPickOne"
							values={{ count: install.loadable.length }}
						>
							{#snippet value(text)}
								<b class="font-semibold text-foreground"
									>{text}</b
								>
							{/snippet}
						</Message>
					{:else}
						<Message
							key="library.installMod.foundRecognised"
							values={{ count: install.candidates.length }}
						>
							{#snippet value(text)}
								<b class="font-semibold text-foreground"
									>{text}</b
								>
							{/snippet}
						</Message>
						·
						<Message
							key="library.installMod.foundInstallable"
							values={{ count: install.loadable.length }}
						>
							{#snippet value(text)}
								<b class="font-semibold text-foreground"
									>{text}</b
								>
							{/snippet}
						</Message>
					{/if}
				</span>
			</p>

			{#snippet candidateBody(candidate: Candidate)}
				<span class="flex min-w-0 flex-1 flex-col gap-1">
					<b class="truncate text-lg font-semibold"
						>{candidate.name}</b
					>
					{#if candidate.problem}
						<span
							class="flex items-center gap-1 text-sm text-status-missing"
						>
							<TriangleAlertIcon class="size-3" />
							{candidate.problem}
						</span>
					{:else}
						<span class="flex flex-wrap gap-x-5 gap-y-1 text-sm">
							{#each factsOf(candidate) as fact (fact.label)}
								<span class="flex gap-1.5">
									<span class="text-muted-foreground">
										{factLabel(fact)}
									</span>
									<span class="font-mono text-foreground-2">
										{factValue(fact)}
									</span>
								</span>
							{/each}
						</span>
					{/if}
				</span>
				<span
					class="shrink-0 text-md text-muted-foreground tabular-nums"
				>
					{formatSize(candidate.size_bytes)}
				</span>
			{/snippet}

			{#if install.isSingle}
				<RadioGroup.Root
					class="flex flex-col gap-2"
					aria-label={t('library.installMod.candidates')}
					value={install.onlySelected?.id ?? ''}
					onValueChange={pickSingle}
				>
					{#each install.candidates as candidate (candidate.id)}
						<label class={candidateClass(candidate)}>
							<RadioGroup.Item
								value={candidate.id}
								disabled={candidate.problem !== null}
								class="mt-1"
							/>
							{@render candidateBody(candidate)}
						</label>
					{/each}
				</RadioGroup.Root>
			{:else}
				<div
					class="flex flex-col gap-2"
					role="group"
					aria-label={t('library.installMod.candidates')}
				>
					{#each install.candidates as candidate (candidate.id)}
						<label class={candidateClass(candidate)}>
							<Checkbox
								checked={install.isSelected(candidate)}
								disabled={candidate.problem !== null}
								onCheckedChange={() =>
									install.toggle(candidate)}
								class="mt-1"
							/>
							{@render candidateBody(candidate)}
						</label>
					{/each}
				</div>
			{/if}

			{#if install.onlySelected}
				<Field.Field>
					<Field.Label for="install-name">
						{t('library.installMod.nameLabel')}
					</Field.Label>
					<Input
						id="install-name"
						value={install.name}
						oninput={(event) =>
							install.setName(event.currentTarget.value)}
						aria-invalid={!install.name.trim()}
					/>
				</Field.Field>
			{/if}

			{#if profilesStore.active}
				<Field.Field orientation="horizontal">
					<Checkbox
						id="install-profile"
						bind:checked={addToProfile}
					/>
					<Field.Label for="install-profile" class="font-normal">
						{t('library.installMod.addToProfile', {
							profile: profilesStore.active.name,
						})}
					</Field.Label>
				</Field.Field>
			{/if}

			{#if install.error}
				<Field.Error>{install.error}</Field.Error>
			{/if}

			<Dialog.Footer>
				<Button variant="ghost" onclick={() => install.changeSource()}>
					{t('library.installMod.back')}
				</Button>
				<Button
					disabled={!install.canInstall}
					onclick={() => void install.install().then(finish)}
				>
					<PackageIcon />
					{t('library.installMod.install', {
						count: install.selectedCandidates.length,
					})}
				</Button>
			</Dialog.Footer>
		{:else}
			<Progress value={overallProgress} class="h-2" />
			<ul class="flex flex-col gap-3 text-md">
				{#each progressSteps as { step, state } (step)}
					<li
						class={cn(
							'flex items-center gap-2.5',
							state === 'pending' && 'text-muted-foreground'
						)}
					>
						{#if state === 'done'}
							<CircleCheckIcon class="size-4 text-status-ok" />
						{:else if state === 'active'}
							<Spinner class="size-4" />
						{:else}
							<span
								class="mx-0.5 size-3 rounded-full border-[1.5px] border-current"
							></span>
						{/if}
						<span class="truncate tabular-nums">
							{progressText(step, state)}
						</span>
					</li>
				{/each}
			</ul>
			<Dialog.Footer>
				<Button variant="ghost" onclick={close}
					>{t('common.cancel')}</Button
				>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root
	open={install.nothingFound}
	onOpenChange={(open) => {
		if (!open) skipSource();
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('library.installMod.nothing.title')}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('library.installMod.nothing.description', {
					game: gameTitle,
					file: install.inspection?.source.name ?? '',
				})}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<div class="flex flex-col gap-1 rounded-lg bg-tone-1 px-3 py-2 text-sm">
			<span class="text-xs text-muted-foreground uppercase">
				{t('library.installMod.nothing.expects', { game: gameTitle })}
			</span>
			{#if install.inspection}
				<span>{t(install.inspection.nothing_installable_key)}</span>
			{/if}
		</div>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.close')}</AlertDialog.Cancel>
			<AlertDialog.Action
				variant="secondary"
				onclick={() => {
					install.changeSource();
					void pick();
				}}
			>
				{t('library.installMod.nothing.pickAnother')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root
	open={install.currentDuplicate !== null}
	onOpenChange={(open) => {
		if (!open) install.dismissDuplicates();
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('library.installMod.duplicate.title')}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('library.installMod.duplicate.description', {
					name: install.currentDuplicate?.candidate.name ?? '',
					owner: install.currentDuplicate?.owner.displayTitle ?? '',
					source: install.currentDuplicate
						? t(
								`library.sources.${install.currentDuplicate.owner.source}`
							)
						: '',
				})}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer class="sm:justify-between">
			<Button
				variant="ghost"
				onclick={() => void install.skipDuplicate().then(afterSkip)}
			>
				{t('library.installMod.duplicate.skip')}
			</Button>
			<span class="flex gap-2">
				{#if install.inspection?.identities_can_coexist}
					<Button
						variant="secondary"
						onclick={() => void install.keepBoth().then(finish)}
					>
						{t('library.installMod.duplicate.keepBoth')}
					</Button>
				{/if}
				{#if install.currentDuplicate?.owner.folder && install.currentDuplicate.owner.source !== 'steam'}
					<Button
						onclick={() =>
							void install.replaceDuplicate().then(finish)}
					>
						{t('library.installMod.duplicate.replace')}
					</Button>
				{/if}
			</span>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
