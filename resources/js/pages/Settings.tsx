import { Form, Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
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

            <div className="space-y-8">
                <div>
                    <h1 className="font-serif text-3xl tracking-tight text-white">Connections &amp; API Settings</h1>
                    <p className="mt-1 text-sm text-zinc-400">
                        Manage scrobbler tokens, Spotify polling, and the public JSON endpoints for your website.
                    </p>
                </div>

                {newToken && (
                    <section className="rounded-2xl border border-amber-500/40 bg-amber-500/10 p-5">
                        <p className="text-xs font-semibold tracking-wider text-amber-300 uppercase">
                            Token created: {newToken.name}
                        </p>
                        <p className="mt-1 text-xs text-amber-100/80">
                            Copy this token now—Rewind stores only its SHA-256 hash and cannot show it again.
                        </p>
                        <div className="mt-3 flex items-center gap-2">
                            <code className="grow overflow-x-auto rounded-xl border border-amber-500/30 bg-zinc-950 px-3.5 py-2 font-mono text-xs text-amber-200">
                                {newToken.plaintext}
                            </code>
                            <button
                                type="button"
                                onClick={() => copyText('new-token', newToken.plaintext)}
                                className="cursor-pointer shrink-0 rounded-xl bg-amber-500 px-3.5 py-2 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
                            >
                                {copiedKey === 'new-token' ? 'Copied' : 'Copy'}
                            </button>
                        </div>
                    </section>
                )}

                <section className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-6">
                    <h2 className="text-sm font-semibold tracking-wide text-zinc-200 uppercase">
                        Scrobbler API Tokens (ListenBrainz &amp; Bearer)
                    </h2>
                    <p className="mt-1 text-xs text-zinc-400">
                        Use a token with Web Scrobbler, Pano Scrobbler, Navidrome, or any ListenBrainz-compatible client
                        pointed at{' '}
                        <code className="rounded bg-zinc-800 px-1.5 py-0.5 text-zinc-200">
                            {endpoints.listenbrainz_base}
                        </code>
                        .
                    </p>

                    <Form action="/settings/tokens" method="post" resetOnSuccess className="mt-4 flex flex-wrap gap-2">
                        {({ errors, processing }) => (
                            <>
                                <div className="min-w-60 grow">
                                    <input
                                        type="text"
                                        name="name"
                                        required
                                        placeholder="Token label (e.g. Web Scrobbler, Pano Android)"
                                        className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2 text-sm text-white placeholder-zinc-500 focus:border-amber-400 focus:outline-none"
                                    />
                                    {errors.name && <p className="mt-1 text-xs text-rose-400">{errors.name}</p>}
                                </div>
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="cursor-pointer rounded-xl bg-amber-500 px-4 py-2 text-sm font-semibold text-zinc-950 transition-colors hover:bg-amber-400 disabled:opacity-50"
                                >
                                    {processing ? 'Creating...' : 'Create token'}
                                </button>
                            </>
                        )}
                    </Form>

                    {tokens.length > 0 && (
                        <ul className="mt-5 divide-y divide-zinc-800/70">
                            {tokens.map((token) => (
                                <li
                                    key={token.id}
                                    className="flex items-center justify-between gap-4 py-3 first:pt-0 last:pb-0"
                                >
                                    <div>
                                        <p className="text-sm font-medium text-zinc-100">{token.name}</p>
                                        <p className="mt-0.5 font-mono text-xs text-zinc-500">
                                            {token.token_prefix}•••••••• ·{' '}
                                            {token.last_used_at
                                                ? `used ${formatRelativeTime(token.last_used_at)}`
                                                : 'never used'}
                                        </p>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() => revokeToken(token.id)}
                                        className="cursor-pointer rounded-lg border border-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-300 transition-colors hover:border-rose-500/40 hover:bg-rose-500/10 hover:text-rose-300"
                                    >
                                        Revoke
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>

                <section className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-6">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <h2 className="text-sm font-semibold tracking-wide text-zinc-200 uppercase">
                                Spotify Scheduled Sync
                            </h2>
                            <p className="mt-1 text-xs text-zinc-400">
                                Automatically polls Spotify&apos;s recently played endpoint every 15 minutes and stores
                                encrypted OAuth tokens locally.
                            </p>
                        </div>

                        {spotify.connected ? (
                            <div className="flex items-center gap-2">
                                {spotify.needs_reauth ? (
                                    <a
                                        href="/connections/spotify/redirect"
                                        className="rounded-xl bg-amber-500 px-4 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-amber-400"
                                    >
                                        Reconnect Spotify
                                    </a>
                                ) : (
                                    <button
                                        type="button"
                                        onClick={triggerSpotifySync}
                                        className="cursor-pointer rounded-xl bg-emerald-500 px-4 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-emerald-400"
                                    >
                                        Sync now
                                    </button>
                                )}
                                <button
                                    type="button"
                                    onClick={disconnectSpotify}
                                    className="cursor-pointer rounded-xl border border-zinc-700 px-3.5 py-2 text-xs font-medium text-zinc-300 hover:border-rose-500/40 hover:text-rose-300"
                                >
                                    Disconnect
                                </button>
                            </div>
                        ) : spotify.configured ? (
                            <a
                                href="/connections/spotify/redirect"
                                className="rounded-xl bg-emerald-500 px-4 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-emerald-400"
                            >
                                Connect Spotify
                            </a>
                        ) : (
                            <span className="rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-xs text-zinc-400">
                                Set SPOTIFY_CLIENT_ID &amp; SPOTIFY_CLIENT_SECRET in .env
                            </span>
                        )}
                    </div>

                    {spotify.connected && (
                        <div className="mt-4 rounded-xl border border-zinc-800 bg-zinc-950/70 p-4 text-xs text-zinc-300">
                            <p>
                                Connected account:{' '}
                                <span className="font-semibold text-white">
                                    {spotify.display_name ?? 'Spotify User'}
                                </span>
                            </p>
                            <p className="mt-1 text-zinc-400">
                                Last sync:{' '}
                                {spotify.last_synced_at
                                    ? formatRelativeTime(spotify.last_synced_at)
                                    : 'Pending first sync'}
                            </p>
                            {spotify.last_error && (
                                <p className="mt-2 text-rose-400">Last error: {spotify.last_error}</p>
                            )}
                        </div>
                    )}
                </section>

                <section className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-6">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <h2 className="text-sm font-semibold tracking-wide text-zinc-200 uppercase">
                                Public Personal Website API
                            </h2>
                            <p className="mt-1 text-xs text-zinc-400">
                                {public_profile
                                    ? 'CORS-enabled, cache-friendly JSON endpoints you can fetch directly from your personal site.'
                                    : 'Disabled — public API endpoints currently return 404 for your username.'}
                            </p>
                        </div>

                        <button
                            type="button"
                            onClick={togglePublicProfile}
                            className={`cursor-pointer rounded-xl px-3.5 py-2 text-xs font-semibold transition-colors ${
                                public_profile
                                    ? 'border border-zinc-700 text-zinc-200 hover:bg-zinc-800'
                                    : 'bg-amber-500 text-zinc-950 hover:bg-amber-400'
                            }`}
                        >
                            {public_profile ? 'Make Private' : 'Enable Public API'}
                        </button>
                    </div>

                    {public_profile && (
                        <div className="mt-4 space-y-2.5">
                            {[
                                { key: 'now', label: 'Now Playing', url: endpoints.public_now_playing },
                                { key: 'recent', label: 'Recent Tracks', url: endpoints.public_recent },
                                { key: 'stats', label: 'Listening Stats', url: endpoints.public_stats },
                            ].map((item) => (
                                <div
                                    key={item.key}
                                    className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-950/80 px-3.5 py-2.5"
                                >
                                    <div className="min-w-0">
                                        <p className="text-[11px] font-medium text-zinc-400">{item.label}</p>
                                        <code className="block truncate font-mono text-xs text-zinc-200">
                                            {item.url}
                                        </code>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() => copyText(item.key, item.url)}
                                        className="cursor-pointer shrink-0 rounded-lg border border-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-800"
                                    >
                                        {copiedKey === item.key ? 'Copied' : 'Copy'}
                                    </button>
                                </div>
                            ))}
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
