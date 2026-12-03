import { router, usePoll } from '@inertiajs/react';
import type { ReactNode } from 'react';
import type { ListenItem, ListeningStats, NowPlayingItem, RankedAlbum } from '../types/rewind';
import { formatDurationMs, formatHours, formatRelativeTime } from '../types/rewind';
import { useArtworkLightbox } from './ArtworkLightbox';
import DitheredImage from './DitheredImage';
import SectionBand from './SectionBand';
import TrackArtwork from './TrackArtwork';

// Rules are drawn on the cells, the same way the Overview columns draw theirs, so the two grids' dividers share
// one set of column edges. A gap would take its pixels out of the row first and shift every divider.
const ALBUM_CELL_RULES =
    'border-rule max-sm:even:border-l sm:[&:not(:nth-child(4n))]:border-r max-sm:[&:not(:nth-last-child(-n+2))]:border-b sm:[&:not(:nth-last-child(-n+4))]:border-b';

// The server asks Spotify what is playing every ten seconds; the page keeps up at the same pace.
const REFRESH_MS = 10_000;
const LIVE_PROPS = ['now_playing', 'recent', 'stats', 'profile', 'spotify_last_synced_at'];

const RANGES = [
    { value: '7d', label: '7D' },
    { value: '30d', label: '30D' },
    { value: '90d', label: '90D' },
    { value: 'all', label: 'ALL' },
];

/** The range bar and the Overview, Top charts, Top albums and Recent bands shared by the dashboard and public profiles. */
export default function ListeningReport({
    path,
    range,
    intro,
    now_playing,
    stats,
    recent,
    recentAction,
    emptyRecent,
}: {
    path: string;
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

    function selectRange(nextRange: string) {
        router.get(path, { range: nextRange }, { preserveState: true, preserveScroll: true });
    }

    return (
        <>
            {/* Sub-header context & range bar */}
            <div className="flex flex-wrap items-stretch justify-between border-b border-rule bg-paper">
                <div className="flex items-center px-4 py-3 text-sm text-ink sm:px-5">{intro}</div>

                <div
                    role="group"
                    aria-label="Time range"
                    className="flex w-full items-stretch divide-x divide-rule border-t border-rule sm:w-auto sm:border-t-0 sm:border-l"
                >
                    {RANGES.map((item) => (
                        <button
                            key={item.value}
                            type="button"
                            onClick={() => selectRange(item.value)}
                            className={`grow cursor-pointer px-4 py-3 font-mono text-xs transition-colors focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:w-14 sm:grow-0 sm:px-0 ${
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
                <div className={`grid grow ${now_playing ? 'lg:grid-cols-12' : 'grid-cols-1'}`}>
                    <div
                        className={`${
                            now_playing ? 'lg:col-span-8 lg:border-r lg:border-rule' : ''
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
                        <div className="flex flex-col border-t border-rule bg-paper lg:col-span-4 lg:border-t-0">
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
                                    <p className="truncate text-base font-medium text-ink">{now_playing.track_name}</p>
                                    <p className="mt-0.5 truncate text-sm text-ink-muted">{now_playing.artist_name}</p>
                                    {now_playing.release_name && (
                                        <p className="mt-0.5 truncate font-mono text-xs text-ink-subtle">
                                            {now_playing.release_name}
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
                <div className="grid grow divide-y divide-rule lg:grid-cols-2 lg:divide-x lg:divide-y-0">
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
                                            <span className="truncate text-ink transition-colors group-hover:text-accent">
                                                <span className="mr-2.5 font-mono text-xs text-ink-subtle group-hover:text-accent">
                                                    {String(index + 1).padStart(2, '0')}
                                                </span>
                                                <span className="font-medium">{artist.artist_name}</span>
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
                                                <p className="truncate text-sm font-medium text-ink group-hover:text-accent">
                                                    {track.track_name}
                                                </p>
                                                <p className="truncate text-xs text-ink-muted">{track.artist_name}</p>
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
                    <ul className="grid grid-cols-2 sm:grid-cols-4">
                        {stats.top_albums.map((album, index) => (
                            <AlbumTile
                                key={`${album.artist_name}-${album.release_name}`}
                                album={album}
                                rank={index + 1}
                            />
                        ))}
                        {Array.from({ length: (4 - (stats.top_albums.length % 4)) % 4 }, (_, index) => (
                            <li
                                key={`filler-${index}`}
                                aria-hidden="true"
                                className={`aspect-square bg-paper ${ALBUM_CELL_RULES}`}
                            />
                        ))}
                    </ul>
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
                    <ul className="grow divide-y divide-rule/15">
                        {recent.map((listen) => (
                            <li
                                key={listen.id}
                                className="group flex items-center justify-between gap-4 px-5 py-3 transition-colors hover:bg-brand-tint sm:px-6"
                            >
                                <div className="flex min-w-0 items-center gap-3.5">
                                    <TrackArtwork
                                        src={listen.artwork_url}
                                        alt={listen.release_name ?? listen.track_name}
                                        artist={listen.artist_name}
                                    />
                                    <div className="min-w-0">
                                        <p className="truncate text-sm font-medium text-ink group-hover:text-accent">
                                            {listen.track_name}
                                        </p>
                                        <p className="truncate text-xs text-ink-muted">
                                            {listen.artist_name}
                                            {listen.release_name ? ` — ${listen.release_name}` : ''}
                                        </p>
                                    </div>
                                </div>
                                <div className="flex shrink-0 items-center gap-4 text-xs text-ink-muted">
                                    <span className="hidden border border-rule bg-paper px-2 py-0.5 font-mono text-xs text-ink sm:inline">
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
            </SectionBand>
        </>
    );
}

function AlbumTile({ album, rank }: { album: RankedAlbum; rank: number }) {
    const plays = `${album.plays.toLocaleString()} ${album.plays === 1 ? 'play' : 'plays'}`;
    const { open, lightbox } = useArtworkLightbox(
        album.artwork_url,
        album.release_name,
        `${album.artist_name} · ${plays}`,
    );

    return (
        <li className={`group relative aspect-square overflow-hidden bg-brand ${ALBUM_CELL_RULES}`}>
            {album.artwork_url ? (
                <DitheredImage src={album.artwork_url} alt="" pixels={112} className="absolute inset-0 size-full" />
            ) : (
                <svg
                    aria-hidden="true"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    className="absolute top-1/2 left-1/2 size-1/3 -translate-x-1/2 -translate-y-[60%] text-white/70"
                >
                    <rect x="4" y="4" width="16" height="16" />
                    <circle cx="12" cy="12" r="4.5" />
                    <circle cx="12" cy="12" r="1" fill="currentColor" />
                </svg>
            )}
            <div className="absolute inset-0 flex flex-col justify-end bg-linear-to-t from-black/85 via-black/25 via-55% to-transparent p-3 text-white sm:p-4">
                <span className="font-mono text-xs text-white/70">{String(rank).padStart(2, '0')}</span>
                <p className="mt-1 line-clamp-2 text-sm leading-snug font-medium sm:text-base">{album.release_name}</p>
                <p className="mt-0.5 truncate text-xs text-white/85 sm:text-sm">{album.artist_name}</p>
                <p className="mt-1 font-mono text-xs text-white/85 tabular-nums">{plays}</p>
            </div>
            {album.artwork_url && (
                <button
                    type="button"
                    aria-label={`View cover: ${album.release_name}`}
                    onClick={open}
                    className="absolute inset-0 cursor-zoom-in focus-visible:outline-2 focus-visible:outline-offset-[-3px] focus-visible:outline-white"
                />
            )}
            {lightbox}
        </li>
    );
}
