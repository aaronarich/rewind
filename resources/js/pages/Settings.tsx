import { Form, Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';
import type { ApiTokenSummary, EndpointUrls, SpotifyStatus } from '../types/rewind';
import { formatRelativeTime } from '../types/rewind';

interface Props {
    tokens: ApiTokenSummary[];
    spotify: SpotifyStatus;
    endpoints: EndpointUrls;
    public_profile: boolean;
}

interface NewTokenFlash {
    name: string;
    plaintext: string;
}

function isNewTokenFlash(value: unknown): value is NewTokenFlash {
    return (
        typeof value === 'object' &&
        value !== null &&
        'name' in value &&
        'plaintext' in value &&
        typeof (value as NewTokenFlash).name === 'string' &&
        typeof (value as NewTokenFlash).plaintext === 'string'
    );
}

export default function Settings({ tokens, spotify, endpoints, public_profile }: Props) {
    const page = usePage();
    const rawNewToken = page.flash?.new_token;
    const newToken = isNewTokenFlash(rawNewToken) ? rawNewToken : null;
    const [copiedKey, setCopiedKey] = useState<string | null>(null);

    function copyText(key: string, value: string) {
        void navigator.clipboard.writeText(value);
        setCopiedKey(key);
        setTimeout(() => setCopiedKey(null), 2000);
    }

    function revokeToken(id: number) {
        router.delete(`/settings/tokens/${id}`, { preserveScroll: true });
    }

    function triggerSpotifySync() {
        router.post('/connections/spotify/sync', {}, { preserveScroll: true });
    }

    function disconnectSpotify() {
        router.delete('/connections/spotify', { preserveScroll: true });
    }

    function togglePublicProfile() {
        router.patch('/settings/visibility', { public_profile: !public_profile }, { preserveScroll: true });
    }

    return (
        <AppLayout>
            <Head title="Settings — Rewind" />

            <div className="border-b border-black bg-white px-4 py-3 text-sm text-black sm:px-5">
                Connections &amp; API settings — Manage scrobbler tokens, Spotify polling, and public website endpoints.
            </div>

            {newToken && (
                <div className="border-b border-black bg-brand-tint px-5 py-4 sm:px-6">
                    <p className="font-mono text-xs font-medium text-brand uppercase">
                        New token created — {newToken.name}
                    </p>
                    <p className="mt-1 text-xs text-ink-muted">
                        Copy this token now. Rewind stores only its SHA-256 hash and cannot show it again.
                    </p>
                    <div className="mt-3 flex items-stretch border border-black bg-white">
                        <code className="grow overflow-x-auto px-3.5 py-2.5 font-mono text-xs text-black">
                            {newToken.plaintext}
                        </code>
                        <button
                            type="button"
                            onClick={() => copyText('new-token', newToken.plaintext)}
                            className="cursor-pointer shrink-0 border-l border-black bg-brand px-4 py-2 text-xs font-medium text-white transition-colors hover:bg-brand-hover"
                        >
                            {copiedKey === 'new-token' ? 'Copied' : 'Copy'}
                        </button>
                    </div>
                </div>
            )}

            {/* Band 1: API Tokens */}
            <SectionBand label="Tokens">
                <div className="grid grow divide-y divide-black lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="p-5 sm:p-6 lg:col-span-4">
                        <p className="font-mono text-xs text-brand">01</p>
                        <h2 className="mt-2 text-base font-medium text-black">Scrobbler API tokens</h2>
                        <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                            Use a token with Web Scrobbler, Pano Scrobbler, Navidrome, or any ListenBrainz-compatible
                            client pointed at{' '}
                            <code className="border border-black/20 bg-surface px-1.5 py-0.5 font-mono text-xs text-black">
                                {endpoints.listenbrainz_base}
                            </code>
                            .
                        </p>
                    </div>

                    <div className="p-5 sm:p-6 lg:col-span-8">
                        <Form action="/settings/tokens" method="post" resetOnSuccess className="w-full">
                            {({ errors, processing }) => (
                                <div>
                                    <div className="flex items-stretch border border-black">
                                        <input
                                            type="text"
                                            name="name"
                                            required
                                            placeholder="Token label (e.g. Web Scrobbler, Pano Android)"
                                            className="min-w-0 grow bg-white px-3.5 py-2.5 text-sm text-black placeholder-ink-subtle focus:bg-brand-tint focus:outline-none"
                                        />
                                        <button
                                            type="submit"
                                            disabled={processing}
                                            className="cursor-pointer shrink-0 border-l border-black bg-brand px-5 py-2.5 text-sm font-medium text-white transition-colors hover:bg-brand-hover disabled:opacity-50"
                                        >
                                            {processing ? 'Creating...' : 'Create token'}
                                        </button>
                                    </div>
                                    {errors.name && <p className="mt-1.5 text-xs text-red-600">{errors.name}</p>}
                                </div>
                            )}
                        </Form>

                        {tokens.length === 0 ? (
                            <p className="mt-5 text-sm text-ink-muted">No active API tokens yet.</p>
                        ) : (
                            <ul className="mt-5 divide-y divide-black/15 border border-black">
                                {tokens.map((token) => (
                                    <li key={token.id} className="flex items-center justify-between gap-4 px-4 py-3">
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-medium text-black">{token.name}</p>
                                            <p className="mt-0.5 font-mono text-xs text-ink-muted">
                                                {token.token_prefix}•••••••• ·{' '}
                                                {token.last_used_at
                                                    ? `used ${formatRelativeTime(token.last_used_at)}`
                                                    : 'never used'}
                                            </p>
                                        </div>
                                        <button
                                            type="button"
                                            onClick={() => revokeToken(token.id)}
                                            className="cursor-pointer shrink-0 border border-black bg-white px-3 py-1.5 font-mono text-xs text-black transition-colors hover:border-red-600 hover:bg-red-600 hover:text-white"
                                        >
                                            Revoke
                                        </button>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </div>
                </div>
            </SectionBand>

            {/* Band 2: Spotify */}
            <SectionBand label="Spotify">
                <div className="grid grow divide-y divide-black lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="p-5 sm:p-6 lg:col-span-4">
                        <p className="font-mono text-xs text-brand">02</p>
                        <h2 className="mt-2 text-base font-medium text-black">Spotify scheduled sync</h2>
                        <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                            Automatically polls Spotify&apos;s recently played endpoint every 15 minutes and stores
                            encrypted OAuth tokens locally.
                        </p>
                    </div>

                    <div className="flex flex-col justify-between gap-5 p-5 sm:p-6 lg:col-span-8">
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <span className="font-mono text-xs text-ink-muted uppercase">
                                Status:{' '}
                                <span className={spotify.connected ? 'text-brand' : 'text-black'}>
                                    {spotify.connected
                                        ? spotify.needs_reauth
                                            ? 'Reconnect required'
                                            : 'Connected'
                                        : spotify.configured
                                          ? 'Ready to connect'
                                          : 'Unconfigured'}
                                </span>
                            </span>

                            {spotify.connected ? (
                                <div className="flex items-stretch divide-x divide-black border border-black">
                                    {spotify.needs_reauth ? (
                                        <a
                                            href="/connections/spotify/redirect"
                                            className="bg-brand px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                                        >
                                            Reconnect Spotify
                                        </a>
                                    ) : (
                                        <button
                                            type="button"
                                            onClick={triggerSpotifySync}
                                            className="cursor-pointer bg-brand px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                                        >
                                            Sync now
                                        </button>
                                    )}
                                    <button
                                        type="button"
                                        onClick={disconnectSpotify}
                                        className="cursor-pointer bg-white px-4 py-2 text-sm text-black transition-colors hover:bg-red-600 hover:text-white"
                                    >
                                        Disconnect
                                    </button>
                                </div>
                            ) : spotify.configured ? (
                                <a
                                    href="/connections/spotify/redirect"
                                    className="border border-black bg-brand px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                                >
                                    → Connect Spotify
                                </a>
                            ) : (
                                <span className="border border-black bg-surface px-3 py-2 font-mono text-xs text-ink-muted">
                                    Set SPOTIFY_CLIENT_ID &amp; SPOTIFY_CLIENT_SECRET in .env
                                </span>
                            )}
                        </div>

                        {spotify.connected && (
                            <div className="grid border border-black bg-surface text-xs sm:grid-cols-2 sm:divide-x sm:divide-black">
                                <div className="p-3.5">
                                    <span className="font-mono text-ink-muted uppercase">Account</span>
                                    <p className="mt-1 text-sm font-medium text-black">
                                        {spotify.display_name ?? 'Spotify User'}
                                    </p>
                                </div>
                                <div className="border-t border-black p-3.5 sm:border-t-0">
                                    <span className="font-mono text-ink-muted uppercase">Last sync</span>
                                    <p className="mt-1 font-mono text-sm text-black">
                                        {spotify.last_synced_at
                                            ? formatRelativeTime(spotify.last_synced_at)
                                            : 'Pending first sync'}
                                    </p>
                                </div>
                                {spotify.last_error && (
                                    <div className="border-t border-black p-3.5 text-red-600 sm:col-span-2">
                                        Last error: {spotify.last_error}
                                    </div>
                                )}
                            </div>
                        )}
                    </div>
                </div>
            </SectionBand>

            {/* Band 3: Public Website API */}
            <SectionBand label="Public API" last>
                <div className="grid grow divide-y divide-black lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="p-5 sm:p-6 lg:col-span-4">
                        <p className="font-mono text-xs text-brand">03</p>
                        <h2 className="mt-2 text-base font-medium text-black">Public personal website API</h2>
                        <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                            {public_profile
                                ? 'CORS-enabled, cache-friendly JSON endpoints you can fetch directly from your personal site.'
                                : 'Disabled — public API endpoints currently return 404 for your username.'}
                        </p>
                    </div>

                    <div className="p-5 sm:p-6 lg:col-span-8">
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <span className="font-mono text-xs text-ink-muted uppercase">
                                Visibility:{' '}
                                <span className={public_profile ? 'text-brand' : 'text-black'}>
                                    {public_profile ? 'Public (200 OK)' : 'Private (404)'}
                                </span>
                            </span>

                            <button
                                type="button"
                                onClick={togglePublicProfile}
                                className={`cursor-pointer border border-black px-4 py-2 text-sm font-medium transition-colors ${
                                    public_profile
                                        ? 'bg-white text-black hover:bg-black hover:text-white'
                                        : 'bg-brand text-white hover:bg-brand-hover'
                                }`}
                            >
                                {public_profile ? 'Make private' : 'Enable public API'}
                            </button>
                        </div>

                        {public_profile && (
                            <div className="mt-5 divide-y divide-black border border-black">
                                {[
                                    { key: 'now', label: 'Now Playing', url: endpoints.public_now_playing },
                                    { key: 'recent', label: 'Recent Tracks', url: endpoints.public_recent },
                                    { key: 'stats', label: 'Listening Stats', url: endpoints.public_stats },
                                ].map((item) => (
                                    <div
                                        key={item.key}
                                        className="flex flex-wrap items-stretch justify-between bg-white"
                                    >
                                        <div className="flex min-w-0 grow items-center gap-3 px-4 py-3">
                                            <span className="shrink-0 bg-brand px-2 py-0.5 font-mono text-xs font-medium text-white">
                                                GET
                                            </span>
                                            <div className="min-w-0">
                                                <p className="text-xs font-medium text-black">{item.label}</p>
                                                <code className="block truncate font-mono text-xs text-ink-muted">
                                                    {item.url}
                                                </code>
                                            </div>
                                        </div>
                                        <button
                                            type="button"
                                            onClick={() => copyText(item.key, item.url)}
                                            className="cursor-pointer shrink-0 border-l border-black bg-white px-4 py-3 font-mono text-xs text-black transition-colors hover:bg-brand hover:text-white"
                                        >
                                            {copiedKey === item.key ? 'Copied' : 'Copy'}
                                        </button>
                                    </div>
                                ))}
                            </div>
                        )}
                    </div>
                </div>
            </SectionBand>
        </AppLayout>
    );
}
