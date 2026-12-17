import { router, usePoll } from '@inertiajs/react';
import { useEffect } from 'react';
import type { ReactNode } from 'react';
import type { ListenItem, ListeningStats, NowPlayingItem } from '../types/rewind';
import { formatDurationMs, formatHours } from '../types/rewind';
import AlbumGrid from './AlbumTile';
import ListenList from './ListenList';
import { MusicLink, albumHref, artistHref, trackHref } from './MusicLinks';
import SectionBand from './SectionBand';
import TrackArtwork from './TrackArtwork';

// The server asks Spotify what is playing every ten seconds. Asking the server twice as often keeps the page at
// most a few seconds behind it; each refresh is a couple of kilobytes.
const REFRESH_MS = 5_000;
const LIVE_PROPS = ['now_playing', 'recent', 'stats', 'profile', 'spotify_last_synced_at'];

const RANGES = [
    { value: '7d', label: '7D' },
    { value: '30d', label: '30D' },
    { value: '90d', label: '90D' },
    { value: '365d', label: '365D' },
    { value: 'all', label: 'ALL' },
];

/** The range bar and the Overview, Top charts, Top albums and Recent bands shared by the dashboard and public profiles. */
export default function ListeningReport({
    path,
    username,
    range,
    intro,
    now_playing,
    stats,
    recent,
    recentAction,
    emptyRecent,
}: {
    path: string;
    /** Whose library the artist, album and track links lead into. */
    username: string;
    range: string;
    intro: ReactNode;
    now_playing: NowPlayingItem | null;
    stats: ListeningStats;
    recent: ListenItem[];
    recentAction?: ReactNode;
    emptyRecent?: ReactNode;
}) {
    const maxArtistPlays = stats.top_artists[0]?.plays ?? 1;

    usePoll(REFRESH_MS, { only: LIVE_PROPS });

    // Browsers slow or freeze timers in a background tab, and phones do it for a locked screen, so coming back
    // would otherwise show whatever was playing when the tab was left until the next tick.
    useEffect(() => {
        const refresh = () => {
            if (document.visibilityState === 'visible') {
                router.reload({ only: LIVE_PROPS });
            }
        };

        document.addEventListener('visibilitychange', refresh);
        window.addEventListener('pageshow', refresh);
        window.addEventListener('online', refresh);

        return () => {
            document.removeEventListener('visibilitychange', refresh);
            window.removeEventListener('pageshow', refresh);
            window.removeEventListener('online', refresh);
        };
    }, []);

    function selectRange(nextRange: string) {
        router.get(path, { range: nextRange }, { preserveState: true, preserveScroll: true });
    }

    return (
        <>
            {/* Sub-header context & range bar */}
            <div className="flex flex-wrap items-stretch justify-between border-b border-rule bg-paper">
                <div className="flex items-center px-5 py-3 text-sm text-ink sm:px-6">{intro}</div>

                <div
                    role="group"
                    aria-label="Time range"
                    className="grid w-full grid-cols-5 items-stretch border-t border-rule sm:flex sm:w-auto sm:border-t-0 sm:border-l"
                >
                    {RANGES.map((item) => (
                        <button
                            key={item.value}
                            type="button"
                            onClick={() => selectRange(item.value)}
                            className={`cursor-pointer border-l border-rule first:border-l-0 px-2 py-3 font-mono text-xs transition-colors focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:w-14 sm:flex-none sm:px-0 ${
                                range === item.value
                                    ? 'bg-brand font-medium text-white'
                                    : 'bg-paper text-ink hover:bg-brand-tint hover:text-accent'
                            }`}
                        >
                            {item.label}
                        </button>
                    ))}
                </div>
            </div>

            {/* Band 1: Metrics & Now Playing frame */}
            <SectionBand label="Overview">
                <div className={`grid grow grid-cols-1 ${now_playing ? 'lg:grid-cols-12' : ''}`}>
                    <div
                        className={`${
                            now_playing ? 'lg:col-span-8' : ''
                        } grid grid-cols-2 sm:grid-cols-4 sm:divide-x sm:divide-rule`}
                    >
                        <div className="flex flex-col justify-between border-b border-rule p-5 sm:border-b-0 sm:p-6">
                            <p className="font-mono text-xs text-ink-muted uppercase">Scrobbles</p>
                            <p className="mt-6 text-4xl font-normal tracking-tight text-ink tabular-nums">
                                {stats.total_listens.toLocaleString()}
                            </p>
                        </div>
                        <div className="flex flex-col justify-between border-b border-l border-rule p-5 sm:border-b-0 sm:border-l-0 sm:p-6">
                            <p className="font-mono text-xs text-ink-muted uppercase">Artists</p>
                            <p className="mt-6 text-4xl font-normal tracking-tight text-ink tabular-nums">
                                {stats.unique_artists.toLocaleString()}
                            </p>
                        </div>
                        <div className="flex flex-col justify-between p-5 sm:p-6">
                            <p className="font-mono text-xs text-ink-muted uppercase">Tracks</p>
                            <p className="mt-6 text-4xl font-normal tracking-tight text-ink tabular-nums">
                                {stats.unique_tracks.toLocaleString()}
                            </p>
                        </div>
                        <div className="flex flex-col justify-between border-l border-rule p-5 sm:border-l-0 sm:p-6">
                            <p className="font-mono text-xs text-accent uppercase">Listening time</p>
                            <p className="mt-6 text-4xl font-normal tracking-tight text-accent tabular-nums">
                                {formatHours(stats.total_listening_ms)}
                            </p>
                        </div>
                    </div>

                    {now_playing && (
                        <div className="flex min-w-0 flex-col border-t border-rule bg-paper lg:col-span-4 lg:border-t-0 lg:border-l">
                            <div className="flex items-center justify-between border-b border-rule bg-brand px-4 py-2 text-white">
                                <div className="flex items-center gap-2">
                                    <span aria-hidden="true" className="inline-flex h-3 items-end gap-0.5">
                                        <span className="eq-bar-1 h-full w-0.5 bg-white" />
                                        <span className="eq-bar-2 h-full w-0.5 bg-white" />
                                        <span className="eq-bar-3 h-full w-0.5 bg-white" />
                                    </span>
                                    <span className="font-mono text-xs font-medium uppercase">Now playing</span>
                                </div>
                                <span className="font-mono text-xs text-white/90">{now_playing.source}</span>
                            </div>
                            <div className="flex grow items-center gap-4 p-4">
                                <TrackArtwork
                                    src={now_playing.artwork_url}
                                    alt={now_playing.release_name ?? now_playing.track_name}
                                    artist={now_playing.artist_name}
                                    size="lg"
                                    accent
                                />
                                <div className="min-w-0 grow">
                                    <p className="truncate text-base font-medium text-ink">
                                        <MusicLink
                                            href={trackHref(username, now_playing.artist_name, now_playing.track_name)}
                                        >
                                            {now_playing.track_name}
                                        </MusicLink>
                                    </p>
                                    <p className="mt-0.5 truncate text-sm text-ink-muted">
                                        <MusicLink href={artistHref(username, now_playing.artist_name)}>
                                            {now_playing.artist_name}
                                        </MusicLink>
                                    </p>
                                    {now_playing.release_name && (
                                        <p className="mt-0.5 truncate font-mono text-xs text-ink-subtle">
                                            <MusicLink
                                                href={albumHref(
                                                    username,
                                                    now_playing.artist_name,
                                                    now_playing.release_name,
                                                )}
                                            >
                                                {now_playing.release_name}
                                            </MusicLink>
                                        </p>
                                    )}
                                </div>
                            </div>
                            {now_playing.duration_ms && (
                                <div className="flex items-center justify-between border-t border-rule px-4 py-1.5 font-mono text-xs text-ink-muted">
                                    <span>Track length</span>
                                    <span className="text-ink">{formatDurationMs(now_playing.duration_ms)}</span>
                                </div>
                            )}
                        </div>
                    )}
                </div>
            </SectionBand>

            {/* Band 2: Top Artists & Top Tracks */}
            <SectionBand label="Top charts">
                <div className="grid grow grid-cols-1 divide-y divide-rule lg:grid-cols-2 lg:divide-x lg:divide-y-0">
                    <div className="min-w-0 p-5 sm:p-6">
                        <div className="flex items-baseline justify-between border-b border-rule pb-3">
                            <h2 className="text-base font-medium text-ink">Top artists</h2>
                            <span className="font-mono text-xs text-ink-muted uppercase">Plays</span>
                        </div>
                        {stats.top_artists.length === 0 ? (
                            <p className="mt-5 text-sm text-ink-muted">No listens recorded for this range yet.</p>
                        ) : (
                            <ul className="mt-5 space-y-4">
                                {stats.top_artists.map((artist, index) => (
                                    <li key={artist.artist_name} className="group space-y-1.5">
                                        <div className="flex items-baseline justify-between gap-3 text-sm">
                                            <span className="truncate text-ink">
                                                <span className="mr-2.5 font-mono text-xs text-ink-subtle group-hover:text-accent">
                                                    {String(index + 1).padStart(2, '0')}
                                                </span>
                                                <MusicLink
                                                    href={artistHref(username, artist.artist_name)}
                                                    className="font-medium"
                                                >
                                                    {artist.artist_name}
                                                </MusicLink>
                                            </span>
                                            <span className="shrink-0 font-mono text-xs text-ink tabular-nums">
                                                {artist.plays}
                                            </span>
                                        </div>
                                        <div className="h-2 w-full bg-brand-soft">
                                            <div
                                                className="h-full bg-brand transition-all duration-300"
                                                style={{
                                                    width: `${Math.max(5, Math.round((artist.plays / maxArtistPlays) * 100))}%`,
                                                }}
                                            />
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </div>

                    <div className="min-w-0 p-5 sm:p-6">
                        <div className="flex items-baseline justify-between border-b border-rule pb-3">
                            <h2 className="text-base font-medium text-ink">Top tracks</h2>
                            <span className="font-mono text-xs text-ink-muted uppercase">Plays</span>
                        </div>
                        {stats.top_tracks.length === 0 ? (
                            <p className="mt-5 text-sm text-ink-muted">No tracks recorded for this range yet.</p>
                        ) : (
                            <ul className="divide-y divide-rule/15">
                                {stats.top_tracks.map((track, index) => (
                                    <li
                                        key={`${track.artist_name}-${track.track_name}`}
                                        className="group flex items-center justify-between gap-3 py-3"
                                    >
                                        <div className="flex min-w-0 items-baseline gap-3">
                                            <span className="w-6 shrink-0 font-mono text-xs text-ink-subtle group-hover:text-accent">
                                                {String(index + 1).padStart(2, '0')}
                                            </span>
                                            <div className="min-w-0">
                                                <p className="truncate text-sm font-medium text-ink">
                                                    <MusicLink
                                                        href={trackHref(username, track.artist_name, track.track_name)}
                                                    >
                                                        {track.track_name}
                                                    </MusicLink>
                                                </p>
                                                <p className="truncate text-xs text-ink-muted">
                                                    <MusicLink href={artistHref(username, track.artist_name)}>
                                                        {track.artist_name}
                                                    </MusicLink>
                                                </p>
                                            </div>
                                        </div>
                                        <span className="shrink-0 border border-accent bg-brand-soft px-2 py-0.5 font-mono text-xs font-medium text-accent tabular-nums">
                                            {track.plays}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </div>
                </div>
            </SectionBand>

            {/* Band 3: Top Albums */}
            <SectionBand label="Top albums">
                <div className="border-b border-rule px-5 py-3 sm:px-6">
                    <h2 className="text-base font-medium text-ink">Top albums</h2>
                </div>
                {stats.top_albums.length === 0 ? (
                    <p className="px-5 py-5 text-sm text-ink-muted sm:px-6">No albums recorded for this range yet.</p>
                ) : (
                    <AlbumGrid albums={stats.top_albums} username={username} ranked />
                )}
            </SectionBand>

            {/* Band 4: Recent Scrobbles */}
            <SectionBand label="Recent" last>
                <div className="flex items-center justify-between border-b border-rule px-5 py-3 sm:px-6">
                    <h2 className="text-base font-medium text-ink">Recent scrobbles</h2>
                    {recentAction}
                </div>

                {recent.length === 0 ? (
                    <div className="flex grow flex-col items-center justify-center p-12 text-center">
                        {emptyRecent ?? <p className="text-sm font-medium text-ink">No scrobbles yet.</p>}
                    </div>
                ) : (
                    <ListenList listens={recent} username={username} />
                )}
            </SectionBand>
        </>
    );
}
