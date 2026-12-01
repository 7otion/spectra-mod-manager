import { Store } from '@7otion-tauri/orm';
import { getVersion } from '@tauri-apps/api/app';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

export class AppStore extends Store {
	isMaximized = $state(false);
	version = $state('');
	isInstallingMod = $state(false);
	isImportingV1 = $state(false);
	isImportingProfile = $state(false);
	isSettingsOpen = $state(false);
	v1Folder = $state<string | null>(null);
	installPaths = $state.raw<readonly string[]>([]);
	sharedProfilePath = $state<string | null>(null);

	constructor() {
		super();
		void getVersion().then((version) => (this.version = version));
		$effect(() => {
			const appWindow = getCurrentWindow();
			let resizeTimer: ReturnType<typeof setTimeout> | undefined;
			const sync = async () => {
				this.isMaximized = await appWindow.isMaximized();
			};
			const unlisten = appWindow.onResized(() => {
				clearTimeout(resizeTimer);
				resizeTimer = setTimeout(sync, 150);
			});
			void sync();
			return () => {
				clearTimeout(resizeTimer);
				void unlisten.then((off) => off());
			};
		});
	}

	openInstallMod(paths: readonly string[] = []): void {
		this.installPaths = paths;
		this.isInstallingMod = true;
	}

	openImportV1(folder: string | null = null): void {
		this.isSettingsOpen = false;
		this.v1Folder = folder;
		this.isImportingV1 = true;
	}

	openImportProfile(path: string | null = null): void {
		this.sharedProfilePath = path;
		this.isImportingProfile = true;
	}

	async openLogsFolder(): Promise<void> {
		await invoke('open_logs_folder');
	}

	async openThirdPartyLicences(): Promise<void> {
		await invoke('open_third_party_licences');
	}
}
