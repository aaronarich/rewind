import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    serverHead: true,
    // The layout draws its own progress: the dither sweep bar in components/Dither.tsx.
    progress: false,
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
