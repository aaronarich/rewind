// Minimal service worker so browsers treat Rewind as an installable PWA
// without caching dynamic Inertia responses or stale auth state.
self.addEventListener('install', () => {
    self.skipWaiting();
});

self.addEventListener('activate', (event) => {
    event.waitUntil(self.clients.claim());
});
