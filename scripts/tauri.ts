import { join } from 'node:path';

type TauriConfig = {
	productName: string;
	version: string;
	plugins: { updater: { endpoints: string[] } };
};

const ROOT = join(import.meta.dir, '..');
const CONFIG_FILE = join(ROOT, 'src-tauri', 'tauri.conf.json');
const CHANGELOG_FILE = join(ROOT, 'CHANGELOG.md');
const KEYS_DIR = join(Bun.env.USERPROFILE ?? '', '.tauri');
const ITEM = /^[-*]\s+(.+)$/;
const VERSION = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;
const VERSION_FILES = [
	{ path: CONFIG_FILE, field: /("version":\s*")([^"]+)(")/ },
	{ path: join(ROOT, 'package.json'), field: /("version":\s*")([^"]+)(")/ },
	{
		path: join(ROOT, 'src-tauri', 'Cargo.toml'),
		field: /^(version\s*=\s*")([^"]+)(")/m,
	},
];
const BUNDLE_DIR = join(
	ROOT,
	'src-tauri',
	'target',
	'release',
	'bundle',
	'nsis'
);
const PLATFORM = 'windows-x86_64';

class Release {
	readonly #config: TauriConfig;

	private constructor(config: TauriConfig) {
		this.#config = config;
	}

	static async read(): Promise<Release> {
		return new Release(await Bun.file(CONFIG_FILE).json());
	}

	static async prepareBuild(): Promise<boolean> {
		const current = (await Release.read()).#config.version;
		const answer = prompt(`Version to build:`, current)?.trim() || current;
		if (!VERSION.test(answer))
			throw new Error(
				`"${answer}" is not a version like 1.0.0 or 1.0.0-beta.2.`
			);
		if (answer !== current) await Release.setVersion(answer);
		if ((await Release.changelogOf(answer)).length) return true;
		return confirm(
			`CHANGELOG.md has no "## ${answer}" with "- " items, so the update shows no changelog. Build anyway?`
		);
	}

	private static async setVersion(version: string): Promise<void> {
		for (const { path, field } of VERSION_FILES) {
			const file = Bun.file(path);
			const text = await file.text();
			if (!field.test(text))
				throw new Error(`No version field found in ${path}.`);
			await Bun.write(path, text.replace(field, `$1${version}$3`));
			console.log(`${path}: ${version}`);
		}
	}

	async sign(): Promise<void> {
		const installer = await this.installer();
		const key = await Release.askForKey();
		const env = { ...Bun.env };
		delete env.TAURI_SIGNING_PRIVATE_KEY;
		const signer = Bun.spawnSync(
			['tauri', 'signer', 'sign', '-f', key, join(BUNDLE_DIR, installer)],
			{ stdio: ['inherit', 'inherit', 'inherit'], env }
		);
		if (signer.exitCode !== 0) process.exit(signer.exitCode ?? 1);
		await this.writeManifest();
	}

	async writeManifest(): Promise<void> {
		const { version } = this.#config;
		const installer = await this.installer();
		const signature = Bun.file(join(BUNDLE_DIR, `${installer}.sig`));
		if (!(await signature.exists()))
			throw new Error(
				`${installer}.sig is missing: run "bun run sign", or build with TAURI_SIGNING_PRIVATE_KEY set.`
			);
		const manifest = {
			version,
			changelog: await Release.changelogOf(version),
			pub_date: new Date().toISOString(),
			platforms: {
				[PLATFORM]: {
					signature: (await signature.text()).trim(),
					url: `${this.repository()}/releases/download/v${version}/${installer.replaceAll(' ', '.')}`,
				},
			},
		};
		const file = join(BUNDLE_DIR, 'latest.json');
		await Bun.write(file, `${JSON.stringify(manifest, null, '\t')}\n`);
		console.log(`\nlatest.json for ${version}: ${file}`);
		console.log(
			manifest.changelog.length
				? `Changelog: ${manifest.changelog.length} items.`
				: `Its changelog is empty: CHANGELOG.md has no "## ${version}" with "- " items.`
		);
	}

	private async installer(): Promise<string> {
		const { productName, version } = this.#config;
		const name = `${productName}_${version}_x64-setup.exe`;
		if (!(await Bun.file(join(BUNDLE_DIR, name)).exists()))
			throw new Error(`${name} is not in ${BUNDLE_DIR}.`);
		return name;
	}

	private repository(): string {
		const [endpoint] = this.#config.plugins.updater.endpoints;
		return endpoint.slice(0, endpoint.indexOf('/releases/'));
	}

	private static async askForKey(): Promise<string> {
		const suggested = await Release.suggestedKey();
		const answer = prompt(
			'Private key file:',
			suggested ?? undefined
		)?.trim();
		const key = (answer || suggested || '').replace(/^"|"$/g, '');
		if (!key || !(await Bun.file(key).exists()))
			throw new Error(`No private key file at "${key}".`);
		return key;
	}

	private static async suggestedKey(): Promise<string | null> {
		const fromEnv = Bun.env.TAURI_SIGNING_PRIVATE_KEY;
		if (fromEnv && (await Bun.file(fromEnv).exists())) return fromEnv;
		const keys: string[] = [];
		for await (const pub of new Bun.Glob('*.pub').scan({ cwd: KEYS_DIR })) {
			const key = join(KEYS_DIR, pub.slice(0, -'.pub'.length));
			if (await Bun.file(key).exists()) keys.push(key);
		}
		return keys.length === 1 ? keys[0] : null;
	}

	private static async changelogOf(version: string): Promise<string[]> {
		const file = Bun.file(CHANGELOG_FILE);
		if (!(await file.exists())) return [];
		const lines = (await file.text()).split(/\r?\n/);
		const start = lines.findIndex((line) =>
			Release.isHeadingOf(line, version)
		);
		if (start === -1) return [];
		const items: string[] = [];
		for (const line of lines.slice(start + 1)) {
			if (line.startsWith('## ')) break;
			const item = ITEM.exec(line.trim());
			if (item) items.push(item[1].trim());
			else if (line.startsWith(' ') && line.trim() && items.length)
				items[items.length - 1] += ` ${line.trim()}`;
		}
		return items;
	}

	private static isHeadingOf(line: string, version: string): boolean {
		const [heading, name] = line.trim().split(/\s+/);
		return heading === '##' && (name === version || name === `v${version}`);
	}
}

const args = Bun.argv.slice(2);
const command = args[0];
if (command === 'sign') await (await Release.read()).sign();
else if (command === 'manifest') await (await Release.read()).writeManifest();
else {
	const isRelease = command === 'build' && !args.includes('--debug');
	if (isRelease && !(await Release.prepareBuild())) process.exit(0);
	const tauri = Bun.spawnSync(['tauri', ...args], {
		stdio: ['inherit', 'inherit', 'inherit'],
	});
	if (tauri.exitCode !== 0) process.exit(tauri.exitCode ?? 1);
	if (isRelease) await (await Release.read()).writeManifest();
}
