import { router, usePoll } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import type { ListenItem, ListeningStats, NowPlayingItem } from '../types/rewind';
import { formatDurationMs, formatHours } from '../types/rewind';
import AlbumGrid from './AlbumTile';
import { BandHeading, MetricGrid, PlayCountBadge, ProportionBar, RankLabel, SourceTag } from './Controls';
import { EmptyBand } from './Dither';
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

    // The pressed range lights up at once; the numbers follow when the server answers.
    const [pendingRange, setPendingRange] = useState<string | null>(null);
    const shownRange = pendingRange ?? range;

    function selectRange(nextRange: string) {
        if (nextRange === shownRange) {
            return;
        }
        router.get(
            path,
            { range: nextRange },
            {
                preserveState: true,
                preserveScroll: true,
                onStart: () => setPendingRange(nextRange),
                onFinish: () => setPendingRange(null),
            },
        );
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
                            aria-pressed={shownRange === item.value}
                            className={`cursor-pointer border-l border-rule first:border-l-0 px-2 py-3 font-mono text-xs transition-colors focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:w-14 sm:flex-none sm:px-0 ${
                                shownRange === item.value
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
                    <MetricGrid
                        className={now_playing ? 'lg:col-span-8' : ''}
                        metrics={[
                            { label: 'Scrobbles', value: stats.total_listens.toLocaleString() },
                            { label: 'Artists', value: stats.unique_artists.toLocaleString() },
                            { label: 'Tracks', value: stats.unique_tracks.toLocaleString() },
                            { label: 'Listening time', value: formatHours(stats.total_listening_ms), accent: true },
                        ]}
                    />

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
                                <SourceTag source={now_playing.source} className="border-white/40! text-white!" />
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
                    <div className="flex min-w-0 flex-col">
                        <BandHeading title="Top artists">Plays</BandHeading>
                        {stats.top_artists.length === 0 ? (
                            <EmptyBand title="No artists in this range yet." compact />
                        ) : (
                            <ol className="space-y-4 p-5 sm:p-6">
                                {stats.top_artists.map((artist, index) => (
                                    <li key={artist.artist_name} className="group space-y-1.5">
                                        <div className="flex items-baseline justify-between gap-3 text-sm">
                                            <span className="flex min-w-0 items-baseline gap-1 text-ink">
                                                <RankLabel rank={index + 1} />
                                                <span className="truncate">
                                                    <MusicLink
                                                        href={artistHref(username, artist.artist_name)}
                                                        className="font-medium"
                                                    >
                                                        {artist.artist_name}
                                                    </MusicLink>
                                                </span>
                                            </span>
                                            <span className="shrink-0 font-mono text-xs text-ink tabular-nums">
                                                {artist.plays.toLocaleString()}
                                            </span>
                                        </div>
                                        <ProportionBar value={artist.plays} peak={maxArtistPlays} />
                                    </li>
                                ))}
                            </ol>
                        )}
                    </div>

                    <div className="flex min-w-0 flex-col">
                        <BandHeading title="Top tracks">Plays</BandHeading>
                        {stats.top_tracks.length === 0 ? (
                            <EmptyBand title="No tracks in this range yet." compact />
                        ) : (
                            <ol className="divide-y divide-rule/15">
                                {stats.top_tracks.map((track, index) => (
                                    <li
                                        key={`${track.artist_name}-${track.track_name}`}
                                        className="group flex items-center justify-between gap-3 px-5 py-3 transition-colors hover:bg-brand-tint sm:px-6"
                                    >
                                        <div className="flex min-w-0 items-baseline gap-3">
                                            <RankLabel rank={index + 1} />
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
                                        <PlayCountBadge plays={track.plays} />
                                    </li>
                                ))}
                            </ol>
                        )}
                    </div>
                </div>
            </SectionBand>

            {/* Band 3: Top Albums */}
            <SectionBand label="Top albums">
                <BandHeading title="Top albums" />
                {stats.top_albums.length === 0 ? (
                    <EmptyBand title="No albums in this range yet." compact />
                ) : (
                    <AlbumGrid albums={stats.top_albums} username={username} ranked />
                )}
            </SectionBand>

            {/* Band 4: Recent Scrobbles */}
            <SectionBand label="Recent" last>
                <BandHeading title="Recent scrobbles">{recentAction}</BandHeading>

                {recent.length === 0 ? (
                    (emptyRecent ?? <EmptyBand title="No scrobbles yet." />)
                ) : (
                    <ListenList listens={recent} username={username} />
                )}
            </SectionBand>
        </>
    );
}
