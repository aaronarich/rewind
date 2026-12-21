import { Head, Link, usePage } from '@inertiajs/react';
import { TagLink } from '../components/Controls';
import { EmptyBand } from '../components/Dither';
import ListeningReport from '../components/ListeningReport';
import { LINK_WASH, PREFETCH } from '../components/MusicLinks';
import AppLayout from '../layouts/AppLayout';
import type { ListenItem, ListeningStats, NowPlayingItem, SharedUser } from '../types/rewind';
import { formatRelativeTime } from '../types/rewind';

interface Props {
    now_playing: NowPlayingItem | null;
    stats: ListeningStats;
    recent: ListenItem[];
    range: string;
    spotify_connected: boolean;
    spotify_last_synced_at: string | null;
}

export default function Dashboard({
    now_playing,
    stats,
    recent,
    range,
    spotify_connected,
    spotify_last_synced_at,
}: Props) {
    const username = usePage<{ auth: { user: SharedUser } }>().props.auth.user.username;

    return (
        <>
            <Head title="Dashboard — Rewind" />

            <ListeningReport
                path="/dashboard"
                username={username}
                range={range}
                intro={
                    spotify_connected
                        ? spotify_last_synced_at
                            ? `Listening overview — Spotify synced ${formatRelativeTime(spotify_last_synced_at)}.`
                            : 'Listening overview — Spotify connected, awaiting first sync.'
                        : 'Listening overview — Connect Spotify or a ListenBrainz scrobbler in Settings.'
                }
                now_playing={now_playing}
                stats={stats}
                recent={recent}
                recentAction={
                    <Link href="/history" {...PREFETCH} className={`text-sm font-medium text-ink ${LINK_WASH}`}>
                        → Full history
                    </Link>
                }
                emptyRecent={
                    <EmptyBand
                        title="Your listening log is empty."
                        action={<TagLink href="/settings">Open settings</TagLink>}
                    >
                        Create an API token for a ListenBrainz scrobbler or connect Spotify, and plays will start
                        landing here.
                    </EmptyBand>
                }
            />
        </>
    );
}

Dashboard.layout = AppLayout;
