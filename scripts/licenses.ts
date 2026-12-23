import { rm } from 'node:fs/promises';
import { dirname, join } from 'node:path';

type FrontendPackage = {
	name: string;
	version: string;
	license: string;
	licenseText: string | null;
};

type CargoMetadata = {
	packages: { name: string; version: string; manifest_path: string }[];
};

const ROOT = join(import.meta.dir, '..');
const TAURI_DIR = join(ROOT, 'src-tauri');
const FRONTEND_FILE = join(ROOT, 'build', 'frontend-licenses.json');
const BACKEND_FILE = join(ROOT, 'build', 'backend-licenses.txt');
const OUTPUT_FILE = join(TAURI_DIR, 'THIRD-PARTY-LICENSES.txt');
const RULE = '-'.repeat(80);
const EXTRA_PACKAGE_DIRS = [
	join(ROOT, '..', '7otion-tauri', 'drag', 'api'),
	join(ROOT, '..', '7otion-tauri', 'order', 'api'),
	join(ROOT, '..', '7otion-tauri', 'orm', 'api'),
	join(ROOT, 'node_modules', '@fontsource-variable', 'cinzel'),
	join(ROOT, 'node_modules', '@fontsource-variable', 'grenze-gotisch'),
	join(ROOT, 'node_modules', '@fontsource', 'macondo'),
];
const HEADER = [
	'Spectra Mod Manager',
	'Third-party software notices',
	'',
	'Spectra Mod Manager is free software under the GNU General Public License v3.0',
	'(LICENSE.txt). It includes the open-source software listed below, each under',
	'its own licence, reproduced in full.',
	'',
	'================================================================================',
	'Interface (JavaScript)',
	'================================================================================',
].join('\n');
const BACKEND_HEADING = [
	'================================================================================',
	'Backend (Rust)',
	'================================================================================',
].join('\n');

class ThirdPartyLicences {
	static async write(): Promise<void> {
		const frontend = await ThirdPartyLicences.frontend();
		const backend = await ThirdPartyLicences.backend();
		const unrar = await ThirdPartyLicences.unrar();
		await Bun.write(
			OUTPUT_FILE,
			`${HEADER}\n${frontend}\n${BACKEND_HEADING}\n${backend}\n${unrar}`
		);
		await rm(FRONTEND_FILE);
		console.log(`Third-party licences: ${OUTPUT_FILE}`);
	}

	private static async frontend(): Promise<string> {
		const file = Bun.file(FRONTEND_FILE);
		if (!(await file.exists()))
			throw new Error(
				`${FRONTEND_FILE} is missing: run "bun run build" first.`
			);
		const bundled: FrontendPackage[] = await file.json();
		const extras = await Promise.all(
			EXTRA_PACKAGE_DIRS.map((dir) => ThirdPartyLicences.packageIn(dir))
		);
		const packages = [
			...Map.groupBy(
				[...bundled, ...extras],
				(item) => `${item.name}@${item.version}`
			).values(),
		].map(([item]) => item);
		const byText = Map.groupBy(
			packages.toSorted((a, b) => a.name.localeCompare(b.name)),
			(item) => item.licenseText?.trim() ?? `(${item.license})`
		);
		return [...byText]
			.map(([text, users]) =>
				[
					RULE,
					`${users[0].license}`,
					'',
					'Used by:',
					...users.map((user) =>
						`  ${user.name} ${user.version}`.trimEnd()
					),
					'',
					text,
					'',
				].join('\n')
			)
			.join('\n');
	}

	private static async packageIn(dir: string): Promise<FrontendPackage> {
		const meta = await Bun.file(join(dir, 'package.json')).json();
		return {
			name: meta.name,
			version: meta.version,
			license: meta.license,
			licenseText: await Bun.file(join(dir, 'LICENSE')).text(),
		};
	}

	private static async unrar(): Promise<string> {
		const result = Bun.spawnSync(
			[
				'cargo',
				'metadata',
				'--format-version',
				'1',
				'--manifest-path',
				join(TAURI_DIR, 'Cargo.toml'),
			],
			{ cwd: TAURI_DIR, stderr: 'pipe' }
		);
		if (result.exitCode !== 0)
			throw new Error(
				`cargo metadata failed:\n${result.stderr.toString()}`
			);
		const metadata: CargoMetadata = JSON.parse(result.stdout.toString());
		const crate = metadata.packages.find(
			(item) => item.name === 'unrar_sys'
		);
		if (!crate) throw new Error('unrar_sys is not among the crates.');
		const file = join(
			dirname(crate.manifest_path),
			'vendor',
			'unrar',
			'license.txt'
		);
		return [
			RULE,
			'UnRAR licence',
			'',
			'Used by:',
			`  UnRAR source code, bundled in unrar_sys ${crate.version}`,
			'',
			(await Bun.file(file).text()).trim(),
			'',
		].join('\n');
	}

	private static async backend(): Promise<string> {
		const result = Bun.spawnSync(
			[
				'cargo',
				'about',
				'generate',
				'--manifest-path',
				join(TAURI_DIR, 'Cargo.toml'),
				'--config',
				join(TAURI_DIR, 'about.toml'),
				'--output-file',
				BACKEND_FILE,
				join(TAURI_DIR, 'about.hbs'),
			],
			{ cwd: TAURI_DIR, stderr: 'pipe' }
		);
		if (result.exitCode !== 0)
			throw new Error(
				`cargo about failed (is cargo-about installed?):\n${result.stderr.toString()}`
			);
		const text = await Bun.file(BACKEND_FILE).text();
		await rm(BACKEND_FILE);
		return text;
	}
}

await ThirdPartyLicences.write();
