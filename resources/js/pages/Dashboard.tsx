import { Head, Link, router } from '@inertiajs/react';
import AppLayout from '../layouts/AppLayout';
import type { ListenItem, ListeningStats, NowPlayingItem } from '../types/rewind';
import { formatDurationMs, formatHours, formatRelativeTime } from '../types/rewind';

interface Props {
    now_playing: NowPlayingItem | null;
    stats: ListeningStats;
    recent: ListenItem[];
    range: string;
    spotify_connected: boolean;
    spotify_last_synced_at: string | null;
}

const RANGES = [
    { value: '7d', label: '7 days' },
    { value: '30d', label: '30 days' },
    { value: '90d', label: '90 days' },
    { value: 'all', label: 'All time' },
];

export default function Dashboard({
    now_playing,
    stats,
    recent,
    range,
    spotify_connected,
    spotify_last_synced_at,
}: Props) {
    const maxArtistPlays = stats.top_artists[0]?.plays ?? 1;

    function selectRange(nextRange: string) {
        router.get('/dashboard', { range: nextRange }, { preserveState: true, preserveScroll: true });
    }

    return (
        <AppLayout>
            <Head title="Dashboard — Rewind" />

            <div className="space-y-8">
                <div className="flex flex-wrap items-end justify-between gap-4">
                    <div>
                        <h1 className="font-serif text-3xl tracking-tight text-white">Listening Overview</h1>
                        <p className="mt-1 text-sm text-zinc-400">
                            {spotify_connected
                                ? spotify_last_synced_at
                                    ? `Spotify connected · last synced ${formatRelativeTime(spotify_last_synced_at)}`
                                    : 'Spotify connected · awaiting first sync'
                                : 'Connect Spotify or a ListenBrainz scrobbler in Settings to start logging plays.'}
                        </p>
                    </div>

                    <div className="inline-flex rounded-xl border border-zinc-800 bg-zinc-900/80 p-1">
                        {RANGES.map((item) => (
                            <button
                                key={item.value}
                                type="button"
                                onClick={() => selectRange(item.value)}
                                className={`cursor-pointer rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
                                    range === item.value
                                        ? 'bg-amber-500 text-zinc-950'
                                        : 'text-zinc-400 hover:text-zinc-200'
                                }`}
                            >
                                {item.label}
                            </button>
                        ))}
                    </div>
                </div>

                {now_playing && (
                    <section className="flex items-center gap-4 rounded-2xl border border-amber-500/30 bg-gradient-to-r from-amber-500/10 via-rose-500/5 to-zinc-900/60 p-5">
                        {now_playing.artwork_url ? (
                            <img
                                src={now_playing.artwork_url}
                                alt={now_playing.release_name ?? now_playing.track_name}
                                className="size-16 shrink-0 rounded-xl object-cover shadow-md"
                            />
                        ) : (
                            <div className="flex size-16 shrink-0 items-center justify-center rounded-xl bg-zinc-800 text-amber-400">
                                <span className="text-xl font-bold">♪</span>
                            </div>
                        )}
                        <div className="min-w-0 grow">
                            <div className="flex items-center gap-2">
                                <span className="inline-block size-2 animate-pulse rounded-full bg-amber-400" />
                                <span className="text-xs font-semibold tracking-wider text-amber-400 uppercase">
                                    Now Playing · {now_playing.source}
                                </span>
                            </div>
                            <p className="mt-1 truncate text-lg font-semibold text-white">{now_playing.track_name}</p>
                            <p className="truncate text-sm text-zinc-300">
                                {now_playing.artist_name}
                                {now_playing.release_name ? ` — ${now_playing.release_name}` : ''}
                            </p>
                        </div>
                    </section>
                )}

                <section className="grid grid-cols-2 gap-4 lg:grid-cols-4">
                    <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-5">
                        <p className="text-xs font-medium text-zinc-400">Scrobbles</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-white">
                            {stats.total_listens.toLocaleString()}
                        </p>
                    </div>
                    <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-5">
                        <p className="text-xs font-medium text-zinc-400">Unique Artists</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-white">
                            {stats.unique_artists.toLocaleString()}
                        </p>
                    </div>
                    <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-5">
                        <p className="text-xs font-medium text-zinc-400">Unique Tracks</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-white">
                            {stats.unique_tracks.toLocaleString()}
                        </p>
                    </div>
                    <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-5">
                        <p className="text-xs font-medium text-zinc-400">Listening Time</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-white">
                            {formatHours(stats.total_listening_ms)}
                        </p>
                    </div>
                </section>

                <div className="grid gap-6 lg:grid-cols-2">
                    <section className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-6">
                        <h2 className="text-sm font-semibold tracking-wide text-zinc-200 uppercase">Top Artists</h2>
                        {stats.top_artists.length === 0 ? (
                            <p className="mt-4 text-sm text-zinc-500">No listens recorded for this range yet.</p>
                        ) : (
                            <ul className="mt-4 space-y-3">
                                {stats.top_artists.map((artist, index) => (
                                    <li key={artist.artist_name} className="space-y-1.5">
                                        <div className="flex items-center justify-between text-sm">
                                            <span className="truncate font-medium text-zinc-100">
                                                <span className="mr-2 font-mono text-xs text-zinc-500">
                                                    {index + 1}.
                                                </span>
                                                {artist.artist_name}
                                            </span>
                                            <span className="ml-3 shrink-0 font-mono text-xs text-zinc-400">
                                                {artist.plays}
                                            </span>
                                        </div>
                                        <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                                            <div
                                                className="h-full rounded-full bg-gradient-to-r from-amber-400 to-rose-500"
                                                style={{
                                                    width: `${Math.max(8, Math.round((artist.plays / maxArtistPlays) * 100))}%`,
                                                }}
                                            />
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>

                    <section className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-6">
                        <h2 className="text-sm font-semibold tracking-wide text-zinc-200 uppercase">Top Tracks</h2>
                        {stats.top_tracks.length === 0 ? (
                            <p className="mt-4 text-sm text-zinc-500">No tracks recorded for this range yet.</p>
                        ) : (
                            <ul className="mt-4 divide-y divide-zinc-800/70">
                                {stats.top_tracks.map((track, index) => (
                                    <li
                                        key={`${track.artist_name}-${track.track_name}`}
                                        className="flex items-center justify-between gap-3 py-2.5 first:pt-0 last:pb-0"
                                    >
                                        <div className="flex min-w-0 items-center gap-3">
                                            <span className="w-5 shrink-0 font-mono text-xs text-zinc-500">
                                                {index + 1}.
                                            </span>
                                            <div className="min-w-0">
                                                <p className="truncate text-sm font-medium text-zinc-100">
                                                    {track.track_name}
                                                </p>
                                                <p className="truncate text-xs text-zinc-400">{track.artist_name}</p>
                                            </div>
                                        </div>
                                        <span className="shrink-0 rounded-full bg-zinc-800 px-2.5 py-0.5 font-mono text-xs text-zinc-300">
                                            {track.plays}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>
                </div>

                <section className="rounded-2xl border border-zinc-800/80 bg-zinc-900/60 p-6">
                    <div className="flex items-center justify-between">
                        <h2 className="text-sm font-semibold tracking-wide text-zinc-200 uppercase">
                            Recent Scrobbles
                        </h2>
                        <Link href="/history" className="text-xs font-medium text-amber-400 hover:text-amber-300">
                            View full history →
                        </Link>
                    </div>

                    {recent.length === 0 ? (
                        <div className="mt-6 rounded-xl border border-dashed border-zinc-800 p-8 text-center">
                            <p className="text-sm text-zinc-300">Your listening log is empty.</p>
                            <p className="mt-1 text-xs text-zinc-500">
                                Head to{' '}
                                <Link href="/settings" className="text-amber-400 underline">
                                    Settings
                                </Link>{' '}
                                to create an API token for Web Scrobbler / Pano Scrobbler or connect Spotify.
                            </p>
                        </div>
                    ) : (
                        <ul className="mt-4 divide-y divide-zinc-800/70">
                            {recent.map((listen) => (
                                <li
                                    key={listen.id}
                                    className="flex items-center justify-between gap-4 py-3 first:pt-0 last:pb-0"
                                >
                                    <div className="flex min-w-0 items-center gap-3.5">
                                        {listen.artwork_url ? (
                                            <img
                                                src={listen.artwork_url}
                                                alt={listen.release_name ?? listen.track_name}
                                                className="size-10 shrink-0 rounded-lg object-cover"
                                            />
                                        ) : (
                                            <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-zinc-800 text-xs text-zinc-500">
                                                ♪
                                            </div>
                                        )}
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-medium text-zinc-100">
                                                {listen.track_name}
                                            </p>
                                            <p className="truncate text-xs text-zinc-400">
                                                {listen.artist_name}
                                                {listen.release_name ? ` · ${listen.release_name}` : ''}
                                            </p>
                                        </div>
                                    </div>
                                    <div className="flex shrink-0 items-center gap-3 text-xs text-zinc-500">
                                        <span className="hidden rounded bg-zinc-800/80 px-2 py-0.5 text-[11px] text-zinc-400 sm:inline">
                                            {listen.source}
                                        </span>
                                        <span className="hidden font-mono sm:inline">
                                            {formatDurationMs(listen.duration_ms)}
                                        </span>
                                        <time dateTime={listen.played_at} title={listen.played_at}>
                                            {formatRelativeTime(listen.played_at)}
                                        </time>
                                    </div>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
