// Returns the edges that sit on a cycle (A → B → A, longer loops, self-loops).
// Uses Tarjan's strongly connected components: an edge is cyclic when both ends
// land in the same component.
export function cyclicEdges<Edge>(
	edges: readonly Edge[],
	from: (edge: Edge) => number,
	to: (edge: Edge) => number
): Edge[] {
	const next: Record<number, number[]> = {};
	for (const edge of edges) (next[from(edge)] ??= []).push(to(edge));
	const order: Record<number, number> = {};
	const low: Record<number, number> = {};
	const component: Record<number, number> = {};
	const onStack: Record<number, true> = {};
	const stack: number[] = [];
	let counter = 0;
	const visit = (node: number): void => {
		order[node] = low[node] = counter++;
		stack.push(node);
		onStack[node] = true;
		for (const target of next[node] ?? []) {
			if (!(target in order)) {
				visit(target);
				low[node] = Math.min(low[node], low[target]);
			} else if (target in onStack) {
				low[node] = Math.min(low[node], order[target]);
			}
		}
		if (low[node] !== order[node]) return;
		let member: number;
		do {
			member = stack.pop()!;
			delete onStack[member];
			component[member] = node;
		} while (member !== node);
	};
	for (const node of Object.keys(next).map(Number))
		if (!(node in order)) visit(node);
	return edges.filter(
		(edge) => component[from(edge)] === component[to(edge)]
	);
}
