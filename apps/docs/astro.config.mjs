// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

const siteUrl = process.env.VERCEL_PROJECT_PRODUCTION_URL
	? `https://${process.env.VERCEL_PROJECT_PRODUCTION_URL}`
	: 'https://keepr-vault.vercel.app';

export default defineConfig({
	site: siteUrl,
	integrations: [
		starlight({
			title: 'Keepr',
			description:
				'Local-first, zero-cloud developer secrets vault for Windows across Desktop, native Terminal UI, and CLI.',
			logo: {
				src: './src/assets/keepr-logo.png',
				alt: 'Keepr Vault',
			},
			favicon: '/favicon.png',
			customCss: ['./src/styles/custom.css'],
			social: [
				{
					icon: 'github',
					label: 'Keepr on GitHub',
					href: 'https://github.com/neutron420/Keepr',
				},
			],
			editLink: {
				baseUrl: 'https://github.com/neutron420/Keepr/edit/main/apps/docs/',
			},
			tableOfContents: {
				minHeadingLevel: 2,
				maxHeadingLevel: 3,
			},
			sidebar: [
				{
					label: 'About Keepr',
					items: [
						{ label: 'What Is Keepr & Why It Exists', slug: 'overview/what-is-keepr' },
						{ label: 'Installation & Building', slug: 'overview/installation' },
					],
				},
				{
					label: 'How to Operate Keepr',
					items: [
						{ label: 'Quick Start (Zero to Running)', slug: 'guides/quick-start' },
						{ label: 'CLI & Interactive Shell', slug: 'guides/cli-and-shell' },
						{ label: 'Terminal UI (vault tui)', slug: 'guides/terminal-ui' },
						{ label: 'Desktop App (keepr.exe)', slug: 'guides/desktop-app' },
						{ label: '.env Migration & Secret Injection', slug: 'guides/env-and-secret-injection' },
						{ label: 'Backups, Rotation & Recovery', slug: 'guides/backup-and-recovery' },
					],
				},
				{
					label: 'Command Reference',
					items: [
						{ label: 'vault CLI Commands', slug: 'reference/cli' },
						{ label: 'Environment Variables & Paths', slug: 'reference/environment-and-paths' },
					],
				},
				{
					label: 'Security & Internals',
					items: [
						{ label: 'Security Controls & Safeguards', slug: 'security/overview' },
						{ label: 'Architecture & Cryptographic Design', slug: 'security/architecture' },
						{ label: 'Threat Model & Limitations', slug: 'security/threat-model-and-limits' },
					],
				},
			],
		}),
	],
});
