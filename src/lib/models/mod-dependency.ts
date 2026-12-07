import { Column, Model, type Transaction } from '@7otion-tauri/orm';

import { oneOf } from '@/lib/values';

import { Mod } from './mod';

export const DEPENDENCY_ORIGINS = ['steam', 'game', 'nexus'] as const;
export type DependencyOrigin = (typeof DEPENDENCY_ORIGINS)[number];

export type DependencyRow = Pick<
	ModDependency,
	| 'mod_id'
	| 'required_ref'
	| 'required_title'
	| 'optional'
	| 'origin'
	| 'notes'
>;

export class ModDependency extends Model<typeof ModDependency.schema> {
	static readonly schema = this.define({
		table: 'mod_dependencies',
		columns: {
			id: Column.integer().primary().generated(),
			mod_id: Column.integer(),
			required_ref: Column.text(),
			required_title: Column.text().nullable(),
			optional: Column.boolean(),
			origin: Column.text<DependencyOrigin>(),
			notes: Column.text().nullable(),
		},
	});

	static readonly mutators = this.mutate({
		origin: oneOf(DEPENDENCY_ORIGINS, 'dependency origin'),
	});

	static readonly relations = {
		mod: this.belongsTo(() => Mod, {
			foreignKey: 'mod_id',
			onDelete: 'cascade',
		}),
	};

	static requirementKeyOf(origin: DependencyOrigin, ref: string): string {
		return `${origin}:${origin === 'game' ? ref.toLowerCase() : ref}`;
	}

	static async reconcile(
		previous: readonly ModDependency[],
		wanted: readonly DependencyRow[],
		tx: Transaction
	): Promise<void> {
		const wantedByKey = Map.groupBy(wanted, (row) =>
			ModDependency.rowKeyOf(row)
		);
		const previousByKey = Map.groupBy(previous, (dependency) =>
			ModDependency.rowKeyOf(dependency)
		);
		const stale: ModDependency[] = [];
		const kept: ModDependency[] = [];
		for (const dependency of previous) {
			const key = ModDependency.rowKeyOf(dependency);
			const row = wantedByKey.get(key)?.[0];
			if (!row || previousByKey.get(key)![0] !== dependency) {
				stale.push(dependency);
				continue;
			}
			dependency.fill({
				required_ref: row.required_ref,
				required_title: row.required_title,
				optional: row.optional,
				notes: row.notes,
			});
			kept.push(dependency);
		}
		const missing = [...wantedByKey].flatMap(([key, [row]]) =>
			previousByKey.has(key) ? [] : [row]
		);
		await ModDependency.deleteMany(stale, tx);
		await ModDependency.updateMany(kept, tx);
		await ModDependency.createMany(missing, tx);
	}

	private static rowKeyOf(row: DependencyRow): string {
		return `${row.mod_id}|${ModDependency.requirementKeyOf(row.origin, row.required_ref)}`;
	}

	get requirementKey(): string {
		return ModDependency.requirementKeyOf(this.origin, this.required_ref);
	}

	get isExternal(): boolean {
		return this.origin === 'nexus' && !/^\d+$/.test(this.required_ref);
	}
}
