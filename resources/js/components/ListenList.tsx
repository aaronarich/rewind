import type { ReactNode } from 'react';
import type { ListenItem } from '../types/rewind';
import { formatDateTime, formatDurationMs, formatRelativeTime, formatTime } from '../types/rewind';
import { TrackLine } from './MusicLinks';
import TrackArtwork from './TrackArtwork';

const TIME_FORMATS = {
    relative: { format: formatRelativeTime, width: 'w-14 sm:w-16' },
    time: { format: formatTime, width: 'w-14 sm:w-16' },
    full: { format: formatDateTime, width: '' },
};

/** Scrobbles, newest first, one per row. `action` adds a control at the end of each row. */
export default function ListenList({
    listens,
    username,
    timestamps = 'relative',
    action,
}: {
    listens: ListenItem[];
    /** Whose library the artist, album and track links lead into. */
    username: string;
    timestamps?: keyof typeof TIME_FORMATS;
    action?: (listen: ListenItem) => ReactNode;
}) {
    const time = TIME_FORMATS[timestamps];

    return (
        <ul className="grow divide-y divide-rule/15">
            {listens.map((listen) => (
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
                        <TrackLine
                            username={username}
                            artist={listen.artist_name}
                            track={listen.track_name}
                            release={listen.release_name}
                        />
                    </div>
                    <div className="flex shrink-0 items-center gap-2 text-xs text-ink-muted sm:gap-4">
                        <span className="hidden border border-rule bg-paper px-2 py-0.5 font-mono text-xs text-ink sm:inline">
                            {listen.source}
                        </span>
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
