<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import ImageOffIcon from '@lucide/svelte/icons/image-off';
	import PuzzleIcon from '@lucide/svelte/icons/puzzle';

	import ModContextMenuItems from '@/components/mod-context-menu-items.svelte';
	import SubscribeRequirementsDialog from '@/components/subscribe-requirements-dialog.svelte';
	import { Button } from '@/components/ui/button';
	import * as ContextMenu from '@/components/ui/context-menu';

	import { formatSize, t } from '@/lib/i18n';
	import ModCover from '@/lib/mod-table/mod-cover.svelte';
	import { sourceIcon } from '@/lib/mod-table/mod-source-icon.svelte';
	import type { Mod, ModDependency } from '@/lib/models';
	import {
		GamesStore,
		LibraryStore,
		ProfilesStore,
		WorkshopDownloadsStore,
		type Requirement,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	type Props = {
		mod: Mod;
		onopen: (mod: Mod) => void;
	};

	type Status = 'on' | 'off' | 'absent';
	type Kind = ModDependency['origin'] | 'external';

	let { mod, onopen }: Props = $props();

	const gamesStore = GamesStore.get();
	const libraryStore = LibraryStore.get();
	const profilesStore = ProfilesStore.get();
	const workshopDownloadsStore = WorkshopDownloadsStore.get();

	let isSubscribing = $state(false);
	let confirming = $state.raw<readonly Requirement[]>([]);

	const dependencies = $derived(libraryStore.dependenciesOf(mod));
	const missing = $derived(
		dependencies.requires.filter(
			(requirement) =>
				requirement.mod === null && !requirement.dependency.optional
		)
	);
	const subscribable = $derived(
		missing.filter(
			(requirement) => requirement.dependency.origin === 'steam'
		)
	);
	const hasGameRules = $derived(
		dependencies.requires.some(
			(requirement) => requirement.dependency.origin === 'game'
		)
	);
	const offCount = $derived(
		dependencies.requires.filter(
			(requirement) =>
				requirement.mod !== null &&
				!requirement.dependency.optional &&
				statusOf(requirement.mod) !== 'on'
		).length
	);

	function kindOf(dependency: ModDependency): Kind {
		if (dependency.isExternal) return 'external';
		return dependency.origin;
	}

	function linkOf(dependency: ModDependency): string | null {
		switch (kindOf(dependency)) {
			case 'external':
				return dependency.required_ref;
			case 'nexus':
				return gamesStore.nexusPageUrl(dependency.required_ref);
			default:
				return null;
		}
	}

	function statusOf(other: Mod): Status {
		const entry = libraryStore
			.placementOf(other)
			.profiles.find(({ profile }) => profile === profilesStore.active);
		if (!entry) return 'absent';
		return entry.isEnabled ? 'on' : 'off';
	}

	function bylineOf(other: Mod): string {
		return [
			other.author_name,
			other.size_bytes === null ? null : formatSize(other.size_bytes),
		]
			.filter(Boolean)
			.join(' · ');
	}

	function askSubscribeMissing(): void {
		if (subscribable.length > 1) confirming = subscribable;
		else void subscribe(subscribable);
	}

	async function confirmSubscribe(): Promise<void> {
		const requirements = confirming;
		confirming = [];
		await subscribe(requirements);
	}

	async function subscribe(
		requirements: readonly Requirement[]
	): Promise<void> {
		isSubscribing = true;
		try {
			await workshopDownloadsStore.subscribe(
				requirements.map(({ dependency }) => ({
					source_ref: dependency.required_ref,
					title: dependency.required_title ?? dependency.required_ref,
				}))
			);
		} finally {
			isSubscribing = false;
		}
	}
</script>

{#snippet row(other: Mod, notes: string | null, isOptional: boolean)}
	{@const status = isOptional ? 'on' : statusOf(other)}
	<ContextMenu.Root>
		<ContextMenu.Trigger>
			{#snippet child({ props })}
				<div
					{...props}
					class="flex min-h-11 items-center gap-2 rounded-lg px-2 py-1.5 text-sm hover:bg-fill-1"
				>
					<button
						type="button"
						class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-left"
						onclick={() => onopen(other)}
					>
						<ModCover mod={other} size="compact" />
						<span class="flex min-w-0 flex-1 flex-col leading-snug">
							<b class="truncate font-semibold">
								{other.displayTitle}
							</b>
							<span
								class={cn(
									'text-xs',
									status === 'on'
										? 'text-muted-foreground'
										: 'text-status-warn'
								)}
							>
								{bylineOf(other)}
							</span>
							{#if notes}
								<span
									class="truncate text-xs text-muted-foreground italic"
								>
									{notes}
								</span>
							{/if}
						</span>
						{#if status === 'on'}
							<ChevronRightIcon
								class="size-4 shrink-0 text-muted-foreground"
							/>
						{/if}
					</button>
					{#if status !== 'on'}
						<Button variant="secondary" size="sm">
							{t('common.enable')}
						</Button>
					{/if}
				</div>
			{/snippet}
		</ContextMenu.Trigger>
		<ContextMenu.Content class="min-w-52">
			<ModContextMenuItems mod={other} />
		</ContextMenu.Content>
	</ContextMenu.Root>
{/snippet}

{#if missing.length || offCount}
	<div
		class="flex items-center gap-2 rounded-lg bg-status-dep/8 px-3 py-2 text-sm text-foreground-2"
	>
		<PuzzleIcon class="size-4 shrink-0 text-status-dep" />
		<span class="flex-1">
			{#if missing.length}
				{t('modDetails.dependencies.summaryMissing', {
					count: missing.length,
				})}
			{/if}
			{#if offCount}
				{t('modDetails.dependencies.summaryOff', { count: offCount })}
			{/if}
		</span>
		{#if subscribable.length}
			<Button
				size="sm"
				disabled={isSubscribing}
				onclick={askSubscribeMissing}
			>
				{t('modDetails.dependencies.subscribeMissing')}
			</Button>
		{/if}
	</div>
{/if}

<section>
	<h3 class="mb-1.5 text-sm font-semibold text-status-dep">
		{t('modDetails.dependencies.requires')}
	</h3>
	{#each dependencies.requires as requirement (requirement.dependency.id)}
		{#if requirement.mod}
			{@render row(
				requirement.mod,
				requirement.dependency.notes,
				requirement.dependency.optional
			)}
		{:else}
			{@const kind = kindOf(requirement.dependency)}
			{@const link = linkOf(requirement.dependency)}
			{@const isOptional = requirement.dependency.optional}
			<ContextMenu.Root>
				<ContextMenu.Trigger>
					{#snippet child({ props })}
						<div
							{...props}
							class={cn(
								'flex min-h-11 items-center gap-2 rounded-lg px-2 py-1.5 text-sm',
								!isOptional && 'bg-status-missing/8'
							)}
						>
							<span
								class="grid size-thumb-compact shrink-0 place-items-center rounded-sm bg-fill-1 text-foreground-4"
							>
								<ImageOffIcon class="size-3.5" />
							</span>
							<span
								class="flex min-w-0 flex-1 flex-col leading-snug"
							>
								<b class="truncate font-semibold">
									{requirement.dependency.required_title ??
										t(
											'modDetails.dependencies.unknownTitle',
											{
												id: requirement.dependency
													.required_ref,
											}
										)}
								</b>
								{#if isOptional}
									<span class="text-xs text-muted-foreground">
										{t(
											'modDetails.dependencies.notInLibrary.optional'
										)}
									</span>
								{:else}
									<span class="text-xs text-status-missing">
										{t(
											`modDetails.dependencies.notInLibrary.${kind}`
										)}
									</span>
								{/if}
								{#if requirement.dependency.notes}
									<span
										class="truncate text-xs text-muted-foreground italic"
									>
										{requirement.dependency.notes}
									</span>
								{/if}
							</span>
							{#if kind === 'steam'}
								<Button
									variant="secondary"
									size="sm"
									disabled={isSubscribing}
									onclick={() => subscribe([requirement])}
								>
									{t('modDetails.dependencies.subscribe')}
								</Button>
							{:else if link}
								<Button
									variant="secondary"
									size="sm"
									onclick={() => openUrl(link)}
								>
									{#if kind === 'nexus'}
										{@render sourceIcon('nexus', 14)}
										{t(
											'modDetails.dependencies.open.nexus'
										)}
									{:else}
										<ExternalLinkIcon />
										{t(
											'modDetails.dependencies.open.external'
										)}
									{/if}
								</Button>
							{/if}
						</div>
					{/snippet}
				</ContextMenu.Trigger>
				<ContextMenu.Content class="min-w-52">
					<ModContextMenuItems
						steamRef={requirement.dependency.origin === 'steam'
							? requirement.dependency.required_ref
							: undefined}
					/>
				</ContextMenu.Content>
			</ContextMenu.Root>
		{/if}
	{:else}
		<p class="text-sm text-muted-foreground">
			{t('modDetails.dependencies.noRequirements')}
		</p>
	{/each}
</section>

<section>
	<h3 class="mb-1.5 text-sm font-semibold text-muted-foreground">
		{t('modDetails.dependencies.requiredBy')}
	</h3>
	{#each dependencies.requiredBy as other (other.id)}
		{@render row(other, null, false)}
	{:else}
		<p class="text-sm text-muted-foreground">
			{t('modDetails.dependencies.notRequired')}
		</p>
	{/each}
</section>

<p class="text-sm text-muted-foreground">{t('modDetails.dependencies.hint')}</p>
{#if hasGameRules}
	<p class="text-sm text-muted-foreground">
		{t(
			`modDetails.dependencies.gameHint.${libraryStore.declaredRequirements}`
		)}
	</p>
{/if}

<SubscribeRequirementsDialog
	bind:open={
		() => confirming.length > 0,
		(isOpen) => {
			if (!isOpen) confirming = [];
		}
	}
	requirements={confirming.map(({ dependency }) => dependency)}
	onconfirm={confirmSubscribe}
/>
