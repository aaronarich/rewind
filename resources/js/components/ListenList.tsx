import { useLayoutEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { puff } from '../lib/pixelField';
import { whimsical } from '../lib/whimsy';
import type { ListenItem } from '../types/rewind';
import { formatDateTime, formatDay, formatDurationMs, formatRelativeTime, formatTime } from '../types/rewind';
import { SourceTag } from './Controls';
import { MusicLink, TrackLine, albumHref } from './MusicLinks';
import TrackArtwork from './TrackArtwork';

const TIME_FORMATS = {
    relative: { format: formatRelativeTime, width: 'w-14 sm:w-16' },
    time: { format: formatTime, width: 'w-14 sm:w-16' },
    full: { format: formatDateTime, width: '' },
};

const ROW = 'group flex items-center justify-between gap-4 px-5 py-3 transition-colors hover:bg-brand-tint sm:px-6';

const LANDING_MS = 440;
// When in the drop the row first touches down, as a share of it.
const TOUCHDOWN = 0.6;

/** Drops rows that turn up at the top of a list into place, each with a puff of pixels. */
function useLandings(listens: ListenItem[], live: boolean) {
    const listRef = useRef<HTMLUListElement>(null);
    const seen = useRef<Set<number> | null>(null);

    useLayoutEffect(() => {
        const known = seen.current;
        seen.current = new Set(listens.map((listen) => listen.id));
        if (!live || !known || !whimsical()) {
            return;
        }

        // Only a run at the top is new. One further down moved up because something above it was deleted.
        const settled = listens.findIndex((listen) => known.has(listen.id));
        const timers = [...(listRef.current?.children ?? [])].slice(0, Math.max(0, settled)).map((row) => {
            row.animate(
                [
                    { opacity: 0, transform: 'translateY(-44px)', easing: 'cubic-bezier(0.5, 0, 1, 0.6)' },
                    { opacity: 1, transform: 'none', offset: TOUCHDOWN, easing: 'ease-out' },
                    { transform: 'translateY(-6px)', offset: 0.8, easing: 'ease-in' },
                    { transform: 'none' },
                ],
                LANDING_MS,
            );

            return setTimeout(() => puff(row.getBoundingClientRect()), LANDING_MS * TOUCHDOWN);
        });

        return () => timers.forEach(clearTimeout);
    }, [listens, live]);

    return listRef;
}

/** Scrobbles, newest first, one per row. `action` adds a control at the end of each row. */
export default function ListenList({
    listens,
    username,
    timestamps = 'relative',
    live = false,
    action,
}: {
    listens: ListenItem[];
    /** Whose library the artist, album and track links lead into. */
    username: string;
    timestamps?: keyof typeof TIME_FORMATS;
    /** The list refreshes itself, so a row that appears at the top is a play that just happened. */
    live?: boolean;
    action?: (listen: ListenItem) => ReactNode;
}) {
    const time = TIME_FORMATS[timestamps];
    const listRef = useLandings(listens, live);

    return (
        <ul ref={listRef} className="grow divide-y divide-rule/15">
            {listens.map((listen) => (
                <li key={listen.id} className={ROW}>
                    <div className="flex min-w-0 items-center gap-3.5">
                        <TrackArtwork
                            src={listen.artwork_url}
                            alt={listen.release_name ?? listen.track_name}
                            artist={listen.artist_name}
                        />
                        <TrackLine
                            username={username}
                            artist={listen.artist_name}
                            track={listen.track_name}
                            release={listen.release_name}
                        />
                    </div>
                    <div className="flex shrink-0 items-center gap-2 text-xs text-ink-muted sm:gap-4">
                        <SourceTag source={listen.source} className="hidden sm:inline" />
                        <span className="hidden font-mono tabular-nums md:inline">
                            {formatDurationMs(listen.duration_ms)}
                        </span>
                        <time
                            dateTime={listen.played_at}
                            title={formatDateTime(listen.played_at)}
                            className={`${time.width} text-right font-mono whitespace-nowrap tabular-nums`}
                        >
                            {time.format(listen.played_at)}
                        </time>
                        {action?.(listen)}
                    </div>
                </li>
            ))}
        </ul>
    );
}

/**
 * Plays of one track, newest first. Every row is the same song, so each leads with when it was played instead of
 * repeating the title and artist down the page.
 */
export function PlayList({ listens, username }: { listens: ListenItem[]; username: string }) {
    return (
        <ul className="grow divide-y divide-rule/15">
            {listens.map((listen) => (
                <li key={listen.id} className={ROW}>
                    <div className="flex min-w-0 items-center gap-3.5">
                        <TrackArtwork
                            src={listen.artwork_url}
                            alt={listen.release_name ?? listen.track_name}
                            artist={listen.artist_name}
                        />
                        <div className="min-w-0">
                            <p className="truncate text-sm font-medium text-ink">
                                <time dateTime={listen.played_at}>{formatDay(listen.played_at)}</time>
                            </p>
                            <p className="truncate text-xs text-ink-muted">
                                <span className="font-mono tabular-nums">{formatTime(listen.played_at)}</span>
                                {listen.release_name && (
                                    <>
                                        {' · '}
                                        <MusicLink href={albumHref(username, listen.artist_name, listen.release_name)}>
                                            {listen.release_name}
                                        </MusicLink>
                                    </>
                                )}
                            </p>
                        </div>
                    </div>
                    <SourceTag source={listen.source} />
                </li>
            ))}
        </ul>
    );
}
