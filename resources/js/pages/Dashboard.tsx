import { Head, Link, router } from '@inertiajs/react';
import TrackArtwork from '../components/TrackArtwork';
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
    { value: '7d', label: '7d' },
    { value: '30d', label: '30d' },
    { value: '90d', label: '90d' },
    { value: 'all', label: 'all' },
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

            <div className="space-y-12">
                <div className="flex flex-wrap items-end justify-between gap-6 border-b-2 border-black pb-7">
                    <div>
                        <p className="font-mono text-xs font-bold tracking-widest text-brand uppercase">
                            [ Listening Overview ]
                        </p>
                        <h1 className="mt-2 font-display text-5xl leading-[0.96] font-extrabold tracking-tight text-black sm:text-6xl">
                            Listening Log<span className="text-brand">.</span>
                        </h1>
                        <p className="mt-3 text-sm font-medium text-ink-muted">
                            {spotify_connected
                                ? spotify_last_synced_at
                                    ? `Spotify synced ${formatRelativeTime(spotify_last_synced_at)}`
                                    : 'Spotify connected · awaiting first sync'
                                : 'Connect Spotify or a ListenBrainz scrobbler in Settings to start archiving plays.'}
                        </p>
                    </div>

                    <div role="group" aria-label="Time range" className="flex flex-wrap items-center gap-1.5">
                        <span className="mr-1 font-mono text-xs text-ink-muted">Range:</span>
                        {RANGES.map((item) => (
                            <button
                                key={item.value}
                                type="button"
                                onClick={() => selectRange(item.value)}
                                className={`cursor-pointer rounded-full border-2 px-3.5 py-1 font-mono text-xs font-bold transition-all ${
                                    range === item.value
                                        ? 'border-brand bg-brand text-white'
                                        : 'border-black bg-white text-black hover:border-brand hover:text-brand'
                                }`}
                            >
                                {item.label}
                            </button>
                        ))}
                    </div>
                </div>

                {now_playing && (
                    <section
                        aria-label="Now playing"
                        className="shadow-brand-hard flex flex-wrap items-center gap-4 rounded-2xl border-2 border-black bg-white p-5 sm:flex-nowrap"
                    >
                        <TrackArtwork
                            src={now_playing.artwork_url}
                            alt={now_playing.release_name ?? now_playing.track_name}
                            size="lg"
                            accent
                        />
                        <div className="min-w-0 grow">
                            <div className="flex flex-wrap items-center gap-2.5">
                                <span aria-hidden="true" className="inline-flex h-3.5 items-end gap-0.5">
                                    <span className="eq-bar-1 h-full w-1 rounded-full bg-brand" />
                                    <span className="eq-bar-2 h-full w-1 rounded-full bg-brand" />
                                    <span className="eq-bar-3 h-full w-1 rounded-full bg-brand" />
                                </span>
                                <span className="font-mono text-xs font-bold tracking-wider text-brand uppercase">
                                    Now Playing
                                </span>
                                <span className="rounded-full border border-black px-2 py-0.5 font-mono text-xs text-black">
                                    {now_playing.source}
                                </span>
                            </div>
                            <p className="mt-1.5 truncate font-display text-2xl font-extrabold tracking-tight text-black">
                                {now_playing.track_name}
                            </p>
                            <p className="truncate text-sm font-medium text-ink-muted">
                                {now_playing.artist_name}
                                {now_playing.release_name ? ` — ${now_playing.release_name}` : ''}
                            </p>
                        </div>
                        {now_playing.duration_ms && (
                            <span className="shrink-0 rounded-full bg-brand-soft px-3 py-1 font-mono text-xs font-bold text-brand">
                                {formatDurationMs(now_playing.duration_ms)}
                            </span>
                        )}
                    </section>
                )}

                <section
                    aria-label="Key metrics"
                    className="grid grid-cols-2 divide-y-2 divide-black rounded-2xl border-2 border-black bg-white sm:grid-cols-4 sm:divide-x-2 sm:divide-y-0"
                >
                    <div className="p-5 sm:p-6">
                        <p className="font-mono text-xs font-bold text-ink-muted uppercase">[ Scrobbles ]</p>
                        <p className="mt-2 font-display text-4xl font-extrabold tracking-tight text-black tabular-nums sm:text-5xl">
                            {stats.total_listens.toLocaleString()}
                        </p>
                    </div>
                    <div className="border-l-2 border-black p-5 sm:border-l-0 sm:p-6">
                        <p className="font-mono text-xs font-bold text-ink-muted uppercase">[ Artists ]</p>
                        <p className="mt-2 font-display text-4xl font-extrabold tracking-tight text-black tabular-nums sm:text-5xl">
                            {stats.unique_artists.toLocaleString()}
                        </p>
                    </div>
                    <div className="p-5 sm:p-6">
                        <p className="font-mono text-xs font-bold text-ink-muted uppercase">[ Tracks ]</p>
                        <p className="mt-2 font-display text-4xl font-extrabold tracking-tight text-black tabular-nums sm:text-5xl">
                            {stats.unique_tracks.toLocaleString()}
                        </p>
                    </div>
                    <div className="border-l-2 border-black bg-brand p-5 text-white sm:border-l-0 sm:rounded-r-xl sm:p-6">
                        <p className="font-mono text-xs font-bold text-white/80 uppercase">[ Time ]</p>
                        <p className="mt-2 font-display text-4xl font-extrabold tracking-tight text-white tabular-nums sm:text-5xl">
                            {formatHours(stats.total_listening_ms)}
                        </p>
                    </div>
                </section>

                <div className="grid gap-10 lg:grid-cols-2">
                    <section>
                        <div className="flex items-baseline justify-between border-b-2 border-black pb-3">
                            <h2 className="font-display text-2xl font-extrabold tracking-tight text-black">
                                Top Artists
                            </h2>
                            <span className="font-mono text-xs font-bold text-brand uppercase">Plays</span>
                        </div>
                        {stats.top_artists.length === 0 ? (
                            <p className="mt-5 text-sm text-ink-muted">No listens recorded for this range yet.</p>
                        ) : (
                            <ul className="mt-5 space-y-4">
                                {stats.top_artists.map((artist, index) => (
                                    <li key={artist.artist_name} className="group space-y-1.5">
                                        <div className="flex items-baseline justify-between gap-3">
                                            <span className="truncate text-base font-bold text-black transition-transform group-hover:translate-x-1 group-hover:text-brand">
                                                <span className="mr-2 font-mono text-xs font-normal text-ink-muted group-hover:text-brand">
                                                    {String(index + 1).padStart(2, '0')}
                                                </span>
                                                {artist.artist_name}
                                            </span>
                                            <span className="shrink-0 font-mono text-xs font-bold text-black tabular-nums">
                                                {artist.plays}
                                            </span>
                                        </div>
                                        <div className="h-2.5 w-full overflow-hidden rounded-full border border-black/15 bg-brand-soft">
                                            <div
                                                className="h-full rounded-full bg-brand transition-all duration-300"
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

                    <section>
                        <div className="flex items-baseline justify-between border-b-2 border-black pb-3">
                            <h2 className="font-display text-2xl font-extrabold tracking-tight text-black">
                                Top Tracks
                            </h2>
                            <span className="font-mono text-xs font-bold text-brand uppercase">Plays</span>
                        </div>
                        {stats.top_tracks.length === 0 ? (
                            <p className="mt-5 text-sm text-ink-muted">No tracks recorded for this range yet.</p>
                        ) : (
                            <ul className="mt-2 divide-y divide-black/15">
                                {stats.top_tracks.map((track, index) => (
                                    <li
                                        key={`${track.artist_name}-${track.track_name}`}
                                        className="group flex items-center justify-between gap-3 py-3"
                                    >
                                        <div className="flex min-w-0 items-baseline gap-3 transition-transform group-hover:translate-x-1">
                                            <span className="w-6 shrink-0 font-mono text-xs text-ink-muted group-hover:text-brand">
                                                {String(index + 1).padStart(2, '0')}
                                            </span>
                                            <div className="min-w-0">
                                                <p className="truncate text-sm font-bold text-black group-hover:text-brand">
                                                    {track.track_name}
                                                </p>
                                                <p className="truncate text-xs text-ink-muted">{track.artist_name}</p>
                                            </div>
                                        </div>
                                        <span className="shrink-0 rounded-full border border-brand bg-brand-soft px-2.5 py-0.5 font-mono text-xs font-bold text-brand tabular-nums">
                                            {track.plays}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>
                </div>

                <section>
                    <div className="flex items-baseline justify-between border-b-2 border-black pb-3">
                        <h2 className="font-display text-2xl font-extrabold tracking-tight text-black">
                            Recent Scrobbles
                        </h2>
                        <Link
                            href="/history"
                            className="font-mono text-xs font-bold text-brand transition-colors hover:underline"
                        >
                            Full history →
                        </Link>
                    </div>

                    {recent.length === 0 ? (
                        <div className="mt-6 rounded-2xl border-2 border-dashed border-black/30 p-10 text-center">
                            <p className="font-display text-lg font-bold text-black">Your listening log is empty.</p>
                            <p className="mt-1.5 text-xs text-ink-muted">
                                Head to{' '}
                                <Link href="/settings" className="font-bold text-brand underline">
                                    Settings
                                </Link>{' '}
                                to create an API token for Web Scrobbler / Pano Scrobbler or connect Spotify.
                            </p>
                        </div>
                    ) : (
                        <ul className="divide-y divide-black/15">
                            {recent.map((listen) => (
                                <li
                                    key={listen.id}
                                    className="group flex items-center justify-between gap-4 py-3.5 transition-colors hover:bg-brand-tint sm:px-3"
                                >
                                    <div className="flex min-w-0 items-center gap-3.5">
                                        <TrackArtwork
                                            src={listen.artwork_url}
                                            alt={listen.release_name ?? listen.track_name}
                                        />
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-bold text-black group-hover:text-brand">
                                                {listen.track_name}
                                            </p>
                                            <p className="truncate text-xs text-ink-muted">
                                                {listen.artist_name}
                                                {listen.release_name ? ` · ${listen.release_name}` : ''}
                                            </p>
                                        </div>
                                    </div>
                                    <div className="flex shrink-0 items-center gap-3 text-xs text-ink-muted">
                                        <span className="hidden rounded-full border border-black/25 bg-white px-2.5 py-0.5 font-mono text-xs text-black sm:inline">
                                            {listen.source}
                                        </span>
                                        <span className="hidden font-mono tabular-nums sm:inline">
                                            {formatDurationMs(listen.duration_ms)}
                                        </span>
                                        <time
                                            dateTime={listen.played_at}
                                            title={listen.played_at}
                                            className="w-16 text-right font-mono tabular-nums"
                                        >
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
