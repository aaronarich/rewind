import { Head, Link, usePage } from '@inertiajs/react';
import ListeningReport from '../components/ListeningReport';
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
        <AppLayout>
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
                    <Link href="/history" className="text-sm text-ink transition-colors hover:text-accent">
                        → <span className="underline decoration-1 underline-offset-4">Full history</span>
                    </Link>
                }
                emptyRecent={
                    <>
                        <p className="text-sm font-medium text-ink">Your listening log is empty.</p>
                        <p className="mt-1.5 text-xs text-ink-muted">
                            Head to{' '}
                            <Link href="/settings" className="text-accent underline underline-offset-4">
                                Settings
                            </Link>{' '}
                            to create an API token or connect Spotify.
                        </p>
                    </>
                }
            />
        </AppLayout>
    );
}
