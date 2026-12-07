import { Column, Model } from '@7otion-tauri/orm';

import { Mod } from './mod';

export type ConflictResolutionKind = 'files' | 'records';

export class ConflictResolution extends Model<
	typeof ConflictResolution.schema
> {
	static readonly schema = this.define({
		table: 'conflict_resolutions',
		columns: {
			id: Column.integer().primary().generated(),
			kind: Column.text<ConflictResolutionKind>(),
			winner_mod_id: Column.integer(),
			loser_mod_id: Column.integer(),
			item: Column.text(),
			fingerprint: Column.text(),
		},
	});

	static readonly relations = {
		winnerMod: this.belongsTo(() => Mod, {
			foreignKey: 'winner_mod_id',
			onDelete: 'cascade',
		}),
		loserMod: this.belongsTo(() => Mod, {
			foreignKey: 'loser_mod_id',
			onDelete: 'cascade',
		}),
	};
}
