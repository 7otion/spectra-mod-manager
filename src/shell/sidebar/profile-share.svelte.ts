import { invoke } from '@tauri-apps/api/core';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { save } from '@tauri-apps/plugin-dialog';

import {
	ProfileEntry,
	ProfileGroupDisabled,
	Separator,
	type Group,
	type Mod,
	type Profile,
} from '@/lib/models';
import {
	SHARED_PROFILE_EXTENSION,
	SHARED_PROFILE_FORMAT,
	SHARED_PROFILE_VERSION,
	type SharedEntry,
	type SharedGroupEntry,
	type SharedMod,
	type SharedProfile,
	type SharedSeparator,
} from '@/lib/shared-profile';
import { GroupsStore, LibraryStore } from '@/lib/store';

export class ProfileShare {
	readonly #groupsStore = GroupsStore.get();
	readonly #libraryStore = LibraryStore.get();

	isOnlyEnabled = $state(true);

	async saveFile(profile: Profile, fileFilter: string): Promise<boolean> {
		const destination = await save({
			defaultPath: `${profile.name}.${SHARED_PROFILE_EXTENSION}`,
			filters: [{ name: fileFilter, extensions: ['json'] }],
		});
		if (!destination) return false;
		await invoke('write_shared_profile', {
			destination,
			profile: await this.snapshot(profile),
		});
		return true;
	}

	async copy(profile: Profile): Promise<void> {
		await writeText(JSON.stringify(await this.snapshot(profile)));
	}

	private async snapshot(profile: Profile): Promise<SharedProfile> {
		const entries = this.#libraryStore.entriesOf(profile);
		const separatorIds = ProfileEntry.separatorIds(entries);
		const separators = Object.fromEntries(
			(separatorIds.length
				? await Separator.query().whereIn('id', separatorIds).toArray()
				: []
			).map((separator) => [separator.id, separator])
		) as Record<number, Separator | undefined>;
		const disabled = Map.groupBy(
			await ProfileGroupDisabled.query()
				.where('profile_id', profile.id)
				.toArray(),
			(row) => ProfileShare.disabledKey(row.group_id, row.mod_id)
		);
		const shared = entries.flatMap((entry): SharedEntry[] => {
			if (entry.mod_id !== null) {
				const mod = this.#libraryStore.modById(entry.mod_id);
				return mod ? [this.sharedMod(mod, entry.enabled)] : [];
			}
			if (entry.separator_id !== null) {
				const separator = separators[entry.separator_id];
				return separator
					? [ProfileShare.sharedSeparator(separator, entry.collapsed)]
					: [];
			}
			const group = this.#groupsStore.byId(entry.group_id!);
			if (!group) return [];
			return [
				{
					kind: 'group',
					name: group.name,
					color: group.color,
					collapsed: entry.collapsed,
					entries: this.membersOf(
						group,
						(mod) =>
							!entry.enabled ||
							disabled.has(
								ProfileShare.disabledKey(group.id, mod.id)
							)
					),
				},
			];
		});
		return {
			format: SHARED_PROFILE_FORMAT,
			version: SHARED_PROFILE_VERSION,
			game_id: profile.game_id,
			name: profile.name,
			entries: this.isOnlyEnabled
				? ProfileShare.enabledOf(shared)
				: shared,
		};
	}

	private membersOf(
		group: Group,
		isDisabled: (mod: Mod) => boolean
	): SharedGroupEntry[] {
		return this.#groupsStore
			.rowsOf(group)
			.map((row) =>
				row.kind === 'mod'
					? this.sharedMod(row.mod, !isDisabled(row.mod))
					: ProfileShare.sharedSeparator(
							row.separator,
							row.entry.collapsed
						)
			);
	}

	private sharedMod(mod: Mod, enabled: boolean): SharedMod {
		return {
			kind: 'mod',
			source: mod.source,
			source_ref: mod.source_ref,
			game_ref: this.#libraryStore.gameFilesOf(mod)[0] ?? null,
			title: mod.title,
			custom_title: mod.custom_title,
			tags: this.#libraryStore.tagsOf(mod).map((tag) => tag.name),
			nexus_mod_id: mod.nexus_mod_id,
			nexus_file_id: mod.nexus_file_id,
			page_url: mod.page_url,
			enabled,
		};
	}

	private static sharedSeparator(
		separator: Separator,
		collapsed: boolean
	): SharedSeparator {
		return {
			kind: 'separator',
			title: separator.title,
			background_color: separator.background_color,
			text_color: separator.text_color,
			collapsed,
		};
	}

	private static enabledOf<T extends SharedEntry>(
		entries: readonly T[]
	): T[] {
		const kept: T[] = [];
		let section: T | null = null;
		for (const entry of entries) {
			if (entry.kind === 'separator') {
				section = entry;
				continue;
			}
			let content = entry;
			if (entry.kind === 'group') {
				const members = ProfileShare.enabledOf(entry.entries);
				if (!members.length) continue;
				content = { ...entry, entries: members };
			} else if (entry.kind === 'mod' && !entry.enabled) continue;
			if (section) kept.push(section);
			section = null;
			kept.push(content);
		}
		return kept;
	}

	private static disabledKey(groupId: number, modId: number): string {
		return `${groupId}:${modId}`;
	}
}
