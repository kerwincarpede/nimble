// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// Served from GitHub Pages at https://kerwincarpede.github.io/nimble/, so
// every link inside the site starts with the /nimble base.
export default defineConfig({
	site: 'https://kerwincarpede.github.io',
	base: '/nimble',
	trailingSlash: 'always',
	integrations: [
		starlight({
			title: 'Nimble',
			description:
				'Open the apps, folders and websites a project needs, put every window where it belongs, and reach it all from one key. For Windows, macOS and Linux.',
			favicon: '/favicon.svg',
			// The picture a shared link to a docs page shows. The home page sets its own.
			head: [{ tag: 'meta', attrs: { property: 'og:image', content: 'https://kerwincarpede.github.io/nimble/social.jpg' } }],
			social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/kerwincarpede/nimble' }],
			editLink: {
				baseUrl: 'https://github.com/kerwincarpede/nimble/edit/main/src/nimble-docs/',
			},
			customCss: ['./src/landing/kit.css', './src/styles/docs.css'],
			components: {
				SiteTitle: './src/components/SiteTitle.astro',
				ThemeProvider: './src/components/ThemeProvider.astro',
				ThemeSelect: './src/components/ThemeSelect.astro',
			},
			sidebar: [
				{ label: 'Start here', items: ['get-started', 'install', 'setup', 'platforms', 'compositors', 'gnome', 'aerospace-yabai', 'glazewm-komorebi', 'fancyzones', 'hyprland-niri', 'settings', 'updates'] },
				{ label: 'Leader Cuts', items: [{ label: 'Overview', slug: 'leader-cuts' }, 'leader-menu', 'hyper-key', 'snippets', 'wayland-keyboard-helper'] },
				{ label: 'Benches', items: [{ label: 'Overview', slug: 'benches' }, 'place-windows'] },
				{ label: 'Workspaces', items: [{ label: 'Overview', slug: 'workspaces' }, 'workspace-shortcuts', 'layouts', 'zones', 'snap-windows', 'workspace-rules', 'mouse-and-trackpad', { label: 'Workspace bar', items: [{ label: 'Overview', slug: 'workspace-bar' }, { label: 'Widgets', slug: 'widgets' }, { label: 'Readings', slug: 'bar-readings' }, { label: 'GitHub', slug: 'bar-github' }, { label: 'AI usage', slug: 'bar-ai-usage' }] }] },
				{ label: 'Themes', items: [{ label: 'Overview', slug: 'themes' }, 'focus-highlight'] },
				{ label: 'Reference', items: ['troubleshooting', 'reset', 'config-files', 'config-reference', 'commands', 'privacy'] },
			],
		}),
	],
});
