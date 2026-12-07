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

    const claudeCodeCommand = `claude mcp add --transport http rewind ${endpoints.mcp_endpoint} --header "Authorization: Bearer <YOUR_API_TOKEN>"`;
    const mcpClientConfig = JSON.stringify(
        {
            mcpServers: {
                rewind: {
                    command: 'npx',
                    args: [
                        '-y',
                        'mcp-remote',
                        endpoints.mcp_endpoint,
                        '--header',
                        'Authorization: Bearer <YOUR_API_TOKEN>',
                    ],
                },
            },
        },
        null,
        2,
    );

    return (
        <AppLayout>
            <Head title="Settings — Rewind" />

            <div className="border-b border-rule bg-paper px-4 py-3 text-sm text-ink sm:px-5">
                Connections &amp; API settings — Manage API tokens, Spotify sync, Claude MCP access, and public website
                endpoints.
            </div>

            {newToken && (
                <div className="border-b border-rule bg-brand-tint px-5 py-4 sm:px-6">
                    <p className="font-mono text-xs font-medium text-accent uppercase">
                        New token created — {newToken.name}
                    </p>
                    <p className="mt-1 text-xs text-ink-muted">
                        Copy this token now. Rewind stores only its SHA-256 hash and cannot show it again.
                    </p>
                    <div className="mt-3 flex items-stretch border border-rule bg-paper">
                        <code className="grow overflow-x-auto px-3.5 py-2.5 font-mono text-xs text-ink">
                            {newToken.plaintext}
                        </code>
                        <button
                            type="button"
                            onClick={() => copyText('new-token', newToken.plaintext)}
                            className="cursor-pointer shrink-0 border-l border-rule bg-brand px-4 py-2 text-xs font-medium text-white transition-colors hover:bg-brand-hover"
                        >
                            {copiedKey === 'new-token' ? 'Copied' : 'Copy'}
                        </button>
                    </div>
                </div>
            )}

            {/* Band 1: API Tokens */}
            <SectionBand label="Tokens">
                <div className="grid grow grid-cols-1 divide-y divide-rule lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="min-w-0 p-5 sm:p-6 lg:col-span-4">
                        <p className="font-mono text-xs text-accent">01</p>
                        <h2 className="mt-2 text-base font-medium text-ink">Scrobbler API tokens</h2>
                        <p className="mt-2 text-sm leading-6 text-ink-muted">
                            Use a token with Web Scrobbler, Pano Scrobbler, Navidrome, or any ListenBrainz-compatible
                            client pointed at{' '}
                            <code className="border border-rule/20 bg-surface px-1.5 py-0.5 font-mono text-xs text-ink">
                                {endpoints.listenbrainz_base}
                            </code>
                            .
                        </p>
                    </div>

                    <div className="min-w-0 p-5 sm:p-6 lg:col-span-8">
                        <Form action="/settings/tokens" method="post" resetOnSuccess className="w-full">
                            {({ errors, processing }) => (
                                <div>
                                    <div className="flex items-stretch border border-rule">
                                        <input
                                            type="text"
                                            name="name"
                                            required
                                            placeholder="Token label (e.g. Web Scrobbler, Pano Android)"
                                            className="min-w-0 grow bg-paper px-3.5 py-2.5 text-sm text-ink placeholder-ink-subtle focus:bg-brand-tint focus:outline-none"
                                        />
                                        <button
                                            type="submit"
                                            disabled={processing}
                                            className="cursor-pointer shrink-0 border-l border-rule bg-brand px-5 py-2.5 text-sm font-medium text-white transition-colors hover:bg-brand-hover disabled:opacity-50"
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
                            <ul className="mt-5 divide-y divide-rule/15 border border-rule">
                                {tokens.map((token) => (
                                    <li key={token.id} className="flex items-center justify-between gap-4 px-4 py-3">
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-medium text-ink">{token.name}</p>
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
                                            className="cursor-pointer shrink-0 border border-rule bg-paper px-3 py-1.5 font-mono text-xs text-ink transition-colors hover:border-red-600 hover:bg-red-600 hover:text-white"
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
                <div className="grid grow grid-cols-1 divide-y divide-rule lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="min-w-0 p-5 sm:p-6 lg:col-span-4">
                        <p className="font-mono text-xs text-accent">02</p>
                        <h2 className="mt-2 text-base font-medium text-ink">Spotify scheduled sync</h2>
                        <p className="mt-2 text-sm leading-6 text-ink-muted">
                            Checks what you&apos;re playing every 10 seconds, records each track as it finishes, and
                            stores encrypted OAuth tokens locally.
                        </p>
                    </div>

                    <div className="flex min-w-0 flex-col justify-between gap-5 p-5 sm:p-6 lg:col-span-8">
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <span className="font-mono text-xs text-ink-muted uppercase">
                                Status:{' '}
                                <span className={spotify.connected ? 'text-accent' : 'text-ink'}>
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
                                <div className="flex items-stretch divide-x divide-rule border border-rule">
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
                                        className="cursor-pointer bg-paper px-4 py-2 text-sm text-ink transition-colors hover:bg-red-600 hover:text-white"
                                    >
                                        Disconnect
                                    </button>
                                </div>
                            ) : spotify.configured ? (
                                <a
                                    href="/connections/spotify/redirect"
                                    className="border border-rule bg-brand px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                                >
                                    → Connect Spotify
                                </a>
                            ) : (
                                <span className="border border-rule bg-surface px-3 py-2 font-mono text-xs text-ink-muted">
                                    Set SPOTIFY_CLIENT_ID &amp; SPOTIFY_CLIENT_SECRET in .env
                                </span>
                            )}
                        </div>

                        {spotify.connected && (
                            <div className="grid border border-rule bg-surface text-xs sm:grid-cols-2 sm:divide-x sm:divide-rule">
                                <div className="p-3.5">
                                    <span className="font-mono text-ink-muted uppercase">Account</span>
                                    <p className="mt-1 text-sm font-medium text-ink">
                                        {spotify.display_name ?? 'Spotify User'}
                                    </p>
                                </div>
                                <div className="border-t border-rule p-3.5 sm:border-t-0">
                                    <span className="font-mono text-ink-muted uppercase">Last sync</span>
                                    <p className="mt-1 font-mono text-sm text-ink">
                                        {spotify.last_synced_at
                                            ? formatRelativeTime(spotify.last_synced_at)
                                            : 'Pending first sync'}
                                    </p>
                                </div>
                                {!spotify.needs_reauth && !spotify.playlist_scopes && (
                                    <div className="flex flex-wrap items-center justify-between gap-3 border-t border-rule bg-brand-tint p-3.5 sm:col-span-2">
                                        <p className="text-xs text-ink">
                                            Reconnect Spotify to grant playlist permissions so Claude can create
                                            playlists from your history.
                                        </p>
                                        <a
                                            href="/connections/spotify/redirect"
                                            className="shrink-0 border border-rule bg-brand px-3 py-1.5 font-mono text-xs font-medium text-white transition-colors hover:bg-brand-hover"
                                        >
                                            Reconnect for playlists
                                        </a>
                                    </div>
                                )}
                                {spotify.last_error && (
                                    <div className="border-t border-rule p-3.5 text-red-600 sm:col-span-2">
                                        Last error: {spotify.last_error}
                                    </div>
                                )}
                            </div>
                        )}
                    </div>
                </div>
            </SectionBand>

            {/* Band 3: Public Website API */}
            <SectionBand label="Public API">
                <div className="grid grow grid-cols-1 divide-y divide-rule lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="min-w-0 p-5 sm:p-6 lg:col-span-4">
                        <p className="font-mono text-xs text-accent">03</p>
                        <h2 className="mt-2 text-base font-medium text-ink">Public personal website API</h2>
                        <p className="mt-2 text-sm leading-6 text-ink-muted">
                            {public_profile
                                ? 'CORS-enabled, cache-friendly JSON endpoints you can fetch directly from your personal site.'
                                : 'Disabled — public API endpoints currently return 404 for your username.'}
                        </p>
                    </div>

                    <div className="min-w-0 p-5 sm:p-6 lg:col-span-8">
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <span className="font-mono text-xs text-ink-muted uppercase">
                                Visibility:{' '}
                                <span className={public_profile ? 'text-accent' : 'text-ink'}>
                                    {public_profile ? 'Public (200 OK)' : 'Private (404)'}
                                </span>
                            </span>

                            <button
                                type="button"
                                onClick={togglePublicProfile}
                                className={`cursor-pointer border border-rule px-4 py-2 text-sm font-medium transition-colors ${
                                    public_profile
                                        ? 'bg-paper text-ink hover:bg-ink hover:text-paper'
                                        : 'bg-brand text-white hover:bg-brand-hover'
                                }`}
                            >
                                {public_profile ? 'Make private' : 'Enable public API'}
                            </button>
                        </div>

                        {public_profile && (
                            <div className="mt-5 divide-y divide-rule border border-rule">
                                {[
                                    { key: 'now', label: 'Now Playing', url: endpoints.public_now_playing },
                                    { key: 'recent', label: 'Recent Tracks', url: endpoints.public_recent },
                                    { key: 'stats', label: 'Listening Stats', url: endpoints.public_stats },
                                ].map((item) => (
                                    <div key={item.key} className="flex items-stretch justify-between bg-paper">
                                        <div className="flex min-w-0 grow items-center gap-3 px-4 py-3">
                                            <span className="shrink-0 bg-brand px-2 py-0.5 font-mono text-xs font-medium text-white">
                                                GET
                                            </span>
                                            <div className="min-w-0">
                                                <p className="text-xs font-medium text-ink">{item.label}</p>
                                                <code className="block truncate font-mono text-xs text-ink-muted">
                                                    {item.url}
                                                </code>
                                            </div>
                                        </div>
                                        <button
                                            type="button"
                                            onClick={() => copyText(item.key, item.url)}
                                            className="cursor-pointer shrink-0 border-l border-rule bg-paper px-4 py-3 font-mono text-xs text-ink transition-colors hover:bg-brand hover:text-white"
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

            {/* Band 4: Claude / MCP Server */}
            <SectionBand label="MCP" last>
                <div className="grid grow grid-cols-1 divide-y divide-rule lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="min-w-0 p-5 sm:p-6 lg:col-span-4">
                        <p className="font-mono text-xs text-accent">04</p>
                        <h2 className="mt-2 text-base font-medium text-ink">Claude / MCP server</h2>
                        <p className="mt-2 text-sm leading-6 text-ink-muted">
                            Connect Claude Code, Claude Desktop, or any Streamable HTTP MCP client using an API token
                            from section 01. Ask Claude about your listening history across years and months, or have it
                            create Spotify playlists directly in your account.
                        </p>
                    </div>

                    <div className="min-w-0 space-y-5 p-5 sm:p-6 lg:col-span-8">
                        <div className="flex items-stretch justify-between border border-rule bg-paper">
                            <div className="flex min-w-0 grow items-center gap-3 px-4 py-3">
                                <span className="shrink-0 bg-brand px-2 py-0.5 font-mono text-xs font-medium text-white">
                                    POST
                                </span>
                                <div className="min-w-0">
                                    <p className="text-xs font-medium text-ink">MCP Streamable HTTP endpoint</p>
                                    <code className="block truncate font-mono text-xs text-ink-muted">
                                        {endpoints.mcp_endpoint}
                                    </code>
                                </div>
                            </div>
                            <button
                                type="button"
                                onClick={() => copyText('mcp-url', endpoints.mcp_endpoint)}
                                className="cursor-pointer shrink-0 border-l border-rule bg-paper px-4 py-3 font-mono text-xs text-ink transition-colors hover:bg-brand hover:text-white"
                            >
                                {copiedKey === 'mcp-url' ? 'Copied' : 'Copy'}
                            </button>
                        </div>

                        <div className="min-w-0 border border-rule bg-surface">
                            <div className="flex items-center justify-between border-b border-rule px-4 py-2.5">
                                <span className="font-mono text-xs text-ink-muted uppercase">Claude Code CLI</span>
                                <button
                                    type="button"
                                    onClick={() => copyText('mcp-cli', claudeCodeCommand)}
                                    className="cursor-pointer border border-rule bg-paper px-3 py-1 font-mono text-xs text-ink transition-colors hover:bg-brand hover:text-white"
                                >
                                    {copiedKey === 'mcp-cli' ? 'Copied' : 'Copy'}
                                </button>
                            </div>
                            <pre className="overflow-x-auto p-4 font-mono text-xs leading-relaxed text-ink">
                                {claudeCodeCommand}
                            </pre>
                        </div>

                        <div className="min-w-0 border border-rule bg-surface">
                            <div className="flex items-center justify-between border-b border-rule px-4 py-2.5">
                                <span className="font-mono text-xs text-ink-muted uppercase">
                                    Claude Desktop (claude_desktop_config.json)
                                </span>
                                <button
                                    type="button"
                                    onClick={() => copyText('mcp-desktop', mcpClientConfig)}
                                    className="cursor-pointer border border-rule bg-paper px-3 py-1 font-mono text-xs text-ink transition-colors hover:bg-brand hover:text-white"
                                >
                                    {copiedKey === 'mcp-desktop' ? 'Copied' : 'Copy'}
                                </button>
                            </div>
                            <pre className="overflow-x-auto p-4 font-mono text-xs leading-relaxed text-ink">
                                {mcpClientConfig}
                            </pre>
                        </div>
                    </div>
                </div>
            </SectionBand>
        </AppLayout>
    );
}
