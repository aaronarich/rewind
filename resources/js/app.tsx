import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import type { ComponentType } from 'react';
import { coverForPage } from './lib/pageTransition';

const pages = import.meta.glob<{ default: ComponentType }>('./pages/**/*.tsx');

void createInertiaApp({
    serverHead: true,
    // The layout draws its own progress: the dither sweep bar in components/Dither.tsx.
    progress: false,
    // Inertia waits for this before it swaps a page in, which is what lets the dither flood cover the old one first.
    resolve: async (name, page) => {
        const load = pages[`./pages/${name}.tsx`];
        if (!load) {
            throw new Error(`Page not found: ${name}`);
        }
        const module = await load();
        if (page) {
            await coverForPage(name, page.url);
        }

        return module.default;
    },
});

if (typeof document !== 'undefined') {
    // Pages fetched ahead of a click are kept for a minute; anything that changes data makes them all suspect.
    router.on('finish', (event) => {
        if (event.detail.visit.method !== 'get') {
            router.flushAll();
        }
    });
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}

if (typeof window !== 'undefined' && 'serviceWorker' in navigator) {
    window.addEventListener('load', () => {
        void navigator.serviceWorker.register('/sw.js').catch(() => {});
    });
}
