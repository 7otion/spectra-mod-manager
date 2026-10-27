<script lang="ts">
	import PlayIcon from '@lucide/svelte/icons/play';

	import { t } from '@/lib/i18n';
	import type { Save } from '@/lib/models';
	import { GamesStore, LaunchStore } from '@/lib/store';
	import { toastError } from '@/lib/utils';

	type Ripple = {
		id: number;
		x: number;
		y: number;
		size: number;
	};

	let { save = null }: { save?: Save | null } = $props();

	const gamesStore = GamesStore.get();
	const launchStore = LaunchStore.get();

	let ripples = $state.raw<Ripple[]>([]);
	let rippleSeq = 0;

	function ripple(event: PointerEvent): void {
		const rect = (
			event.currentTarget as HTMLElement
		).getBoundingClientRect();
		const size = Math.max(rect.width, rect.height) * 2;
		ripples = [
			...ripples,
			{
				id: ++rippleSeq,
				x: event.clientX - rect.left - size / 2,
				y: event.clientY - rect.top - size / 2,
				size,
			},
		];
	}

	function settle(id: number): void {
		ripples = ripples.filter((item) => item.id !== id);
	}

	async function play(): Promise<void> {
		try {
			await launchStore.play({ save });
		} catch (error) {
			toastError(error);
		}
	}
</script>

<button
	type="button"
	class="relative isolate inline-flex h-11 cursor-pointer items-center gap-2.5 overflow-hidden rounded-full bg-pink pr-7 pl-6 font-engraved text-[17px] font-bold tracking-[0.24em] text-pink-ink uppercase hover:bg-pink-hover disabled:cursor-default disabled:opacity-60"
	disabled={launchStore.isRunning ||
		launchStore.isLaunching ||
		!gamesStore.current?.installPath}
	onpointerdown={ripple}
	onclick={play}
>
	{#each ripples as item (item.id)}
		<span
			class="pointer-events-none absolute -z-10 animate-ripple rounded-full bg-white/50"
			style:left="{item.x}px"
			style:top="{item.y}px"
			style:width="{item.size}px"
			style:height="{item.size}px"
			onanimationend={() => settle(item.id)}
		></span>
	{/each}
	<PlayIcon class="size-4 fill-current" />
	{save ? t('loadOrder.play.continue') : t('loadOrder.play.play')}
</button>
