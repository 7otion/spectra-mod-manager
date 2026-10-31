<script lang="ts">
	import { savesUiFor } from '@/games/saves-ui';

	import { GamesStore } from '@/lib/store';

	const gamesStore = GamesStore.get();

	const ui = $derived(savesUiFor(gamesStore.current?.family));
</script>

<ui.page />
