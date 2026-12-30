import { defineConfig } from 'vitepress'

const repo = 'https://github.com/aiden0rchad/open-trscreen'

export default defineConfig({
  lang: 'en-US',
  title: 'Open TRscreen Docs',
  titleTemplate: ':title | Open TRscreen Docs',
  description: 'Put videos, GIFs and a clock on the screen of a Thermalright Frozen Warframe cooler. A light, open replacement for TRCC.',
  base: '/open-trscreen/',
  appearance: 'dark',
  cleanUrls: true,
  lastUpdated: true,
  srcExclude: ['THIRD_PARTY_NOTICES.md'],
  sitemap: { hostname: 'https://aiden0rchad.github.io/open-trscreen/' },
  head: [
    ['link', { rel: 'icon', type: 'image/png', href: '/open-trscreen/icon.png' }],
    ['meta', { name: 'theme-color', content: '#12161f' }],
  ],
  themeConfig: {
    logo: { src: '/icon.png', alt: 'Open TRscreen' },
    siteTitle: 'Open TRscreen Docs',
    nav: [
      { text: 'Install', link: '/getting-started' },
      { text: 'FAQ', link: '/faq' },
      { text: 'Releases', link: '/releases/' },
    ],
    sidebar: [
      {
        text: 'Use it',
        items: [
          { text: 'Install', link: '/getting-started' },
          { text: 'Make a look', link: '/looks' },
          { text: 'The player', link: '/player' },
        ],
      },
      {
        text: 'Help',
        items: [
          { text: 'Troubleshooting', link: '/troubleshooting' },
          { text: 'FAQ', link: '/faq' },
        ],
      },
      {
        text: 'Reference',
        items: [
          { text: 'How it works', link: '/how-it-works' },
          { text: 'Development', link: '/development' },
          { text: 'Releases', link: '/releases/' },
          { text: 'v1.0.0', link: '/releases/v1.0.0' },
        ],
      },
    ],
    search: { provider: 'local' },
    outline: { level: [2, 3], label: 'On this page' },
    editLink: { pattern: `${repo}/edit/main/docs/:path`, text: 'Edit this page on GitHub' },
    lastUpdated: { text: 'Last updated', formatOptions: { dateStyle: 'medium' } },
    socialLinks: [{ icon: 'github', link: repo }],
    footer: { message: `<a href="${repo}/blob/main/LICENSE">MIT licensed</a>`, copyright: 'An unofficial hobby project' },
    darkModeSwitchLabel: 'Theme',
    sidebarMenuLabel: 'Menu',
    returnToTopLabel: 'Back to top',
    externalLinkIcon: true,
  },
})
