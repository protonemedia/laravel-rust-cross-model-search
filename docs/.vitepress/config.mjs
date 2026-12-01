import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

import { createInertiaUiDocsConfig, createInertiaUiSeoTransform, extractInertiaUiDescription, inertiaUiHead } from '@inertiaui/docs-theme'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vitepress'
import llmstxt from 'vitepress-plugin-llms'

import { docsSections } from './sections.mjs'

// Production builds are served from protone.media/open-source-docs/laravel-cross-eloquent-search (see wrangler.jsonc),
// not from the theme's default /<productSlug>/docs/ path on inertiaui.com.
const PRODUCTION = process.env.NODE_ENV === 'production'
const SITE_PATH = '/open-source-docs/laravel-cross-eloquent-search/'
const sharedConfig = createInertiaUiDocsConfig({ productSlug: 'laravel-cross-eloquent-search' })
const DOCS_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const SITE_NAME = 'Laravel Cross Eloquent Search Documentation'
const SITE_TITLE_SUFFIX = 'Laravel Cross Eloquent Search'
const SITE_URL = 'https://protone.media/open-source-docs/laravel-cross-eloquent-search'
const SITE_BASE_URL = 'https://protone.media/open-source-docs/laravel-cross-eloquent-search'
const SITE_DESCRIPTION =
    'Search through multiple models at once with Laravel PHP or Laravel Rust. Sort, paginate, and eager load one combined result.'
const OG_IMAGE = 'https://inertiaui.com/socialcard.jpeg'
const TWITTER_HANDLE = '@pascalbaljet'
const ARTICLE_DEPENDENCIES = 'PHP 8.3+ with Laravel 12+, or Rust 1.99+ with Laravel Rust. MySQL 8.0+, PostgreSQL 12+, or SQLite 3.8+'

const sectionBySlug = new Map(
    docsSections.flatMap((section) => section.items.map(({ link }) => [link.slice(1), { name: section.name, url: `${SITE_URL}${section.canonicalPath}` }])),
)

const transformPageData = createInertiaUiSeoTransform({
    siteName: SITE_NAME,
    siteTitleSuffix: SITE_TITLE_SUFFIX,
    siteUrl: SITE_URL,
    siteBaseUrl: SITE_BASE_URL,
    siteDescription: SITE_DESCRIPTION,
    ogImage: OG_IMAGE,
    articleDependencies: ARTICLE_DEPENDENCIES,
    descriptionForPage(relativePath, fallback) {
        try {
            return extractInertiaUiDescription(fs.readFileSync(path.resolve(DOCS_ROOT, relativePath), 'utf-8'), fallback)
        } catch {
            return fallback
        }
    },
    sectionFor: (slug) => sectionBySlug.get(slug) ?? { name: 'Getting Started', url: `${SITE_URL}/introduction` },
})

export default defineConfig({
    ...sharedConfig,
    base: PRODUCTION ? SITE_PATH : sharedConfig.base,
    outDir: PRODUCTION ? `./dist${SITE_PATH}` : sharedConfig.outDir,
    title: SITE_NAME,
    titleTemplate: `:title - ${SITE_TITLE_SUFFIX}`,
    description: SITE_DESCRIPTION,
    lastUpdated: true,
    sitemap: {
        hostname: `${SITE_URL}/`,
    },
    head: inertiaUiHead([
        ['link', { rel: 'icon', type: 'image/svg+xml', href: `${PRODUCTION ? SITE_PATH : '/'}protone-block.svg` }],
        ['meta', { name: 'referrer', content: 'no-referrer' }],
        ['meta', { name: 'application-name', content: SITE_TITLE_SUFFIX }],
        ['meta', { property: 'og:type', content: 'website' }],
        ['meta', { property: 'og:site_name', content: SITE_NAME }],
        ['meta', { property: 'og:image', content: OG_IMAGE }],
        ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
        ['meta', { name: 'twitter:site', content: TWITTER_HANDLE }],
        ['meta', { name: 'twitter:image', content: OG_IMAGE }],
    ]).filter(([tag, attrs]) => !(tag === 'script' && attrs.src)), // The private docs do not load external analytics.
    themeConfig: {
        ...sharedConfig.themeConfig,
        // The protone.media block instead of the Inertia UI logo; the Inertia UI colors stay.
        logo: { src: '/protone-block.svg', alt: 'Protone Media' },
        logoLink: PRODUCTION ? `${SITE_PATH}introduction` : sharedConfig.themeConfig.logoLink,
        siteTitle: 'Cross Eloquent Search Documentation',
        sidebarMenuLabel: 'Content',

        nav: [
            {
                text: 'Products',
                items: [
                    { text: 'Inertia Table', link: 'https://inertiaui.com/inertia-table/docs/introduction' },
                    { text: 'Inertia Forms', link: 'https://inertiaui.com/inertia-forms/docs/introduction' },
                    { text: 'Inertia Modal', link: 'https://inertiaui.com/inertia-modal/docs/introduction' },
                    { text: 'Inertia Notifications', link: 'https://inertiaui.com/inertia-notifications/docs/introduction' },
                ],
            },
            { text: 'Inertia UI portal', link: 'https://inertiaui.com/login' },
        ],

        sidebar: docsSections.map(({ name, items }) => ({ text: name, items })),
    },
    transformPageData,
    vite: {
        plugins: [llmstxt(), tailwindcss()],
        resolve: { dedupe: ['vue', '@inertiajs/core', '@inertiajs/vue3'] },
    },
})
