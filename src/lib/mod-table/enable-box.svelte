<script lang="ts" module>
	export type EnableBoxState = boolean | 'mixed';

	export { enableBox };
</script>

{#snippet enableBox(
	state: EnableBoxState,
	label: string,
	onclick: (event: MouseEvent) => void
)}
	<button
		type="button"
		role="checkbox"
		aria-checked={state === 'mixed' ? 'mixed' : state}
		aria-label={label}
		class="group/enable grid size-4 cursor-pointer place-items-center outline-0"
		{onclick}
		ondblclick={(event) => event.stopPropagation()}
	>
		<span
			class={[
				'size-2.5 rotate-45 rounded-[2px] transition-[background-color,box-shadow] duration-120',
				state === true &&
					'bg-pink shadow-[0_0_4px_var(--pink),0_0_10px_rgba(255,77,148,0.55)]',
				state === 'mixed' &&
					'bg-pink/25 shadow-[inset_0_0_0_1.5px_var(--pink)]',
				state === false &&
					'shadow-[inset_0_0_0_1.5px_var(--text-4)] group-hover/enable:shadow-[inset_0_0_0_1.5px_var(--text-3)]',
			]}
		></span>
	</button>
{/snippet}
