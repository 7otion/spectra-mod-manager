import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { createViteLicensePlugin } from 'rollup-license-plugin';
import { defineConfig } from 'vite';

import { languagePacks } from './src/lib/i18n/language-packs-plugin.ts';

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
	plugins: [
		languagePacks(),
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules')
						? undefined
						: true,
			},
			adapter: adapter({ fallback: 'index.html' }),
			typescript: {
				config: (config) => {
					config.include.push('../scripts/**/*.ts');
				},
			},
			alias: {
				'@': 'src',
				'@7otion-tauri/drag': '../7otion-tauri/drag/api/src/index.ts',
				'@7otion-tauri/order': '../7otion-tauri/order/api/src/index.ts',
				'@7otion-tauri/orm': '../7otion-tauri/orm/api/src/index.ts',
			},
		}),
		createViteLicensePlugin({
			outputFilename: 'frontend-licenses.json',
			licenseOverrides: { 'svelte-toolbelt': 'MIT', runed: 'MIT' },
		}),
	],
	resolve: {
		dedupe: ['svelte', '@tauri-apps/api'],
	},
	clearScreen: false,
	server: {
		fs: {
			allow: [
				'../7otion-tauri/drag/api/src',
				'../7otion-tauri/order/api/src',
				'../7otion-tauri/orm/api/src',
			],
		},
		port: 2222,
		strictPort: true,
		host: host || false,
		hmr: host
			? {
					protocol: 'ws',
					host,
					port: 2223,
				}
			: undefined,
		watch: {
			ignored: ['**/src-tauri/**'],
		},
		warmup: {
			clientFiles: [
				'./src/routes/**/*.svelte',
				'./src/pages/**/*.svelte',
				'./src/shell/**/*.svelte',
			],
		},
	},
});
