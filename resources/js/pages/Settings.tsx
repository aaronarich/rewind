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

            <div className="space-y-10">
                <div className="border-b-2 border-black pb-7">
                    <p className="font-mono text-xs font-bold tracking-widest text-brand uppercase">
                        [ Configuration ]
                    </p>
                    <h1 className="mt-2 font-display text-5xl leading-[0.96] font-extrabold tracking-tight text-black sm:text-6xl">
                        Settings<span className="text-brand">.</span>
                    </h1>
                    <p className="mt-3 text-sm font-medium text-ink-muted">
                        Manage scrobbler tokens, Spotify polling, and the public JSON endpoints for your website.
                    </p>
                </div>

                {newToken && (
                    <section className="shadow-brand-hard rounded-2xl border-2 border-black bg-brand-tint p-5">
                        <p className="font-mono text-xs font-bold tracking-wider text-brand uppercase">
                            Token created · {newToken.name}
                        </p>
                        <p className="mt-1 text-xs font-medium text-ink-muted">
                            Copy this token now—Rewind stores only its SHA-256 hash and cannot show it again.
                        </p>
                        <div className="mt-3 flex items-center gap-2">
                            <code className="grow overflow-x-auto rounded-xl border-2 border-black bg-white px-3.5 py-2 font-mono text-xs text-black">
                                {newToken.plaintext}
                            </code>
                            <button
                                type="button"
                                onClick={() => copyText('new-token', newToken.plaintext)}
                                className="cursor-pointer shrink-0 rounded-full border-2 border-brand bg-brand px-4 py-2 font-mono text-xs font-bold text-white transition-colors hover:bg-brand-hover"
                            >
                                {copiedKey === 'new-token' ? 'Copied!' : 'Copy'}
                            </button>
                        </div>
                    </section>
                )}

                <section className="rounded-2xl border-2 border-black bg-white p-6">
                    <div className="flex items-baseline gap-2.5">
                        <span className="font-mono text-xs font-bold text-brand">[01]</span>
                        <h2 className="font-display text-xl font-extrabold tracking-tight text-black">
                            Scrobbler API Tokens
                        </h2>
                    </div>
                    <p className="mt-2 text-xs leading-relaxed text-ink-muted">
                        Use a token with Web Scrobbler, Pano Scrobbler, Navidrome, or any ListenBrainz-compatible client
                        pointed at{' '}
                        <code className="rounded border border-black/15 bg-surface px-1.5 py-0.5 font-mono text-black">
                            {endpoints.listenbrainz_base}
                        </code>
                        .
                    </p>

                    <Form action="/settings/tokens" method="post" resetOnSuccess className="mt-5 flex flex-wrap gap-2">
                        {({ errors, processing }) => (
                            <>
                                <div className="min-w-60 grow">
                                    <input
                                        type="text"
                                        name="name"
                                        required
                                        placeholder="Token label (e.g. Web Scrobbler, Pano Android)"
                                        className="w-full rounded-full border-2 border-black bg-white px-4 py-2 text-sm text-black placeholder-ink-subtle transition-colors focus:border-brand focus:outline-none"
                                    />
                                    {errors.name && <p className="mt-1 text-xs text-red-600">{errors.name}</p>}
                                </div>
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="cursor-pointer rounded-full border-2 border-brand bg-brand px-5 py-2 font-mono text-xs font-bold text-white transition-colors hover:border-brand-hover hover:bg-brand-hover disabled:opacity-50"
                                >
                                    {processing ? 'Creating...' : '+ Create token'}
                                </button>
                            </>
                        )}
                    </Form>

                    {tokens.length > 0 && (
                        <ul className="mt-6 divide-y divide-black/15 border-t-2 border-black/15">
                            {tokens.map((token) => (
                                <li key={token.id} className="flex items-center justify-between gap-4 py-3.5 last:pb-0">
                                    <div className="min-w-0">
                                        <p className="truncate text-sm font-bold text-black">{token.name}</p>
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
                                        className="cursor-pointer shrink-0 rounded-full border-2 border-black bg-white px-3.5 py-1 font-mono text-xs font-bold text-black transition-colors hover:border-red-600 hover:bg-red-600 hover:text-white"
                                    >
                                        Revoke
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>

                <section className="rounded-2xl border-2 border-black bg-white p-6">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <div className="flex items-baseline gap-2.5">
                                <span className="font-mono text-xs font-bold text-brand">[02]</span>
                                <h2 className="font-display text-xl font-extrabold tracking-tight text-black">
                                    Spotify Scheduled Sync
                                </h2>
                            </div>
                            <p className="mt-2 text-xs leading-relaxed text-ink-muted">
                                Automatically polls Spotify&apos;s recently played endpoint every 15 minutes and stores
                                encrypted OAuth tokens locally.
                            </p>
                        </div>

                        {spotify.connected ? (
                            <div className="flex items-center gap-2">
                                {spotify.needs_reauth ? (
                                    <a
                                        href="/connections/spotify/redirect"
                                        className="rounded-full border-2 border-brand bg-brand px-4 py-1.5 font-mono text-xs font-bold text-white transition-colors hover:bg-brand-hover"
                                    >
                                        Reconnect Spotify
                                    </a>
                                ) : (
                                    <button
                                        type="button"
                                        onClick={triggerSpotifySync}
                                        className="cursor-pointer rounded-full border-2 border-brand bg-brand px-4 py-1.5 font-mono text-xs font-bold text-white transition-colors hover:bg-brand-hover"
                                    >
                                        Sync now
                                    </button>
                                )}
                                <button
                                    type="button"
                                    onClick={disconnectSpotify}
                                    className="cursor-pointer rounded-full border-2 border-black bg-white px-4 py-1.5 font-mono text-xs font-bold text-black transition-colors hover:border-red-600 hover:bg-red-600 hover:text-white"
                                >
                                    Disconnect
                                </button>
                            </div>
                        ) : spotify.configured ? (
                            <a
                                href="/connections/spotify/redirect"
                                className="rounded-full border-2 border-brand bg-brand px-4 py-1.5 font-mono text-xs font-bold text-white transition-colors hover:bg-brand-hover"
                            >
                                Connect Spotify →
                            </a>
                        ) : (
                            <span className="rounded-full border border-black/25 bg-surface px-3 py-1.5 font-mono text-xs text-ink-muted">
                                Set SPOTIFY_CLIENT_ID &amp; SECRET in .env
                            </span>
                        )}
                    </div>

                    {spotify.connected && (
                        <div className="mt-5 rounded-xl border border-black/15 bg-surface p-4 text-xs text-ink-muted">
                            <p>
                                Connected account:{' '}
                                <span className="font-bold text-black">{spotify.display_name ?? 'Spotify User'}</span>
                            </p>
                            <p className="mt-1">
                                Last sync:{' '}
                                <span className="font-mono font-bold text-black">
                                    {spotify.last_synced_at
                                        ? formatRelativeTime(spotify.last_synced_at)
                                        : 'Pending first sync'}
                                </span>
                            </p>
                            {spotify.last_error && (
                                <p className="mt-2 font-bold text-red-600">Last error: {spotify.last_error}</p>
                            )}
                        </div>
                    )}
                </section>

                <section className="rounded-2xl border-2 border-black bg-white p-6">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <div className="flex items-baseline gap-2.5">
                                <span className="font-mono text-xs font-bold text-brand">[03]</span>
                                <h2 className="font-display text-xl font-extrabold tracking-tight text-black">
                                    Public Website JSON API
                                </h2>
                            </div>
                            <p className="mt-2 text-xs leading-relaxed text-ink-muted">
                                {public_profile
                                    ? 'CORS-enabled, cache-friendly JSON endpoints you can fetch directly from your personal site.'
                                    : 'Disabled — public API endpoints currently return 404 for your username.'}
                            </p>
                        </div>

                        <button
                            type="button"
                            onClick={togglePublicProfile}
                            className={`cursor-pointer rounded-full border-2 px-4 py-1.5 font-mono text-xs font-bold transition-colors ${
                                public_profile
                                    ? 'border-black bg-white text-black hover:bg-black hover:text-white'
                                    : 'border-brand bg-brand text-white hover:bg-brand-hover'
                            }`}
                        >
                            {public_profile ? 'Make Private' : 'Enable Public API'}
                        </button>
                    </div>

                    {public_profile && (
                        <div className="mt-5 space-y-2.5">
                            {[
                                { key: 'now', label: 'Now Playing', url: endpoints.public_now_playing },
                                { key: 'recent', label: 'Recent Tracks', url: endpoints.public_recent },
                                { key: 'stats', label: 'Listening Stats', url: endpoints.public_stats },
                            ].map((item) => (
                                <div
                                    key={item.key}
                                    className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-black/20 bg-surface px-4 py-3"
                                >
                                    <div className="min-w-0">
                                        <div className="flex items-center gap-2">
                                            <span className="rounded-full bg-brand px-2 py-0.5 font-mono text-[11px] font-bold text-white">
                                                GET
                                            </span>
                                            <p className="text-xs font-bold text-black">{item.label}</p>
                                        </div>
                                        <code className="mt-1 block truncate font-mono text-xs text-ink-muted">
                                            {item.url}
                                        </code>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() => copyText(item.key, item.url)}
                                        className="cursor-pointer shrink-0 rounded-full border-2 border-black bg-white px-3.5 py-1 font-mono text-xs font-bold text-black transition-colors hover:border-brand hover:bg-brand hover:text-white"
                                    >
                                        {copiedKey === item.key ? 'Copied!' : 'Copy'}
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
