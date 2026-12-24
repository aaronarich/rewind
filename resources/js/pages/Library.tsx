import { Head, router, usePoll } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import AppleUpload, { type AppleUploadProps } from '../components/AppleUpload';
import { BUTTON_PRIMARY, BandHeading, Button, MetricGrid } from '../components/Controls';
import { DitherLoader, EmptyBand } from '../components/Dither';
import { PagedSection } from '../components/Paging';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';

interface Props {
    connected: boolean;
    has_scopes: boolean;
    can_add: boolean;
    running: boolean;
    apple: AppleUploadProps | null;
    snapshot: { status: string; error: string | null; completed_at: string | null } | null;
    counts: { kind: string; total: number; without_isrc: number }[];
    playlists: { id: number; name: string; readable: boolean; reported_total: number; copied: number }[];
}

export default function Library({
    connected,
    has_scopes,
    can_add,
    running,
    apple,
    snapshot,
    counts,
    playlists,
}: Props) {
    const [busy, setBusy] = useState<'take' | 'discard' | null>(null);
    const during = (action: 'take' | 'discard') => ({
        preserveScroll: true,
        onStart: () => setBusy(action),
        onFinish: () => setBusy(null),
    });

    const { start, stop } = usePoll(3_000, {}, { autoStart: false });
    const polling = running || (apple?.working ?? false);
    useEffect(() => {
        if (polling) {
            start();
        }

        return stop;
    }, [polling]);

    const count = (kind: string) => counts.find((row) => row.kind === kind)?.total ?? 0;
    const withoutIsrc = counts.reduce((sum, row) => sum + row.without_isrc, 0);
    const complete = snapshot?.status === 'complete';

    return (
        <>
            <Head title="Library transfer | Rewind" />

            <div className="border-b border-rule bg-paper px-4 py-3 text-sm text-ink sm:px-5">
                Move your library between Spotify and Apple Music. Rewind holds a copy on the way, which you can discard
                when you are done.
            </div>

            <SectionBand label="From Spotify" fill={false}>
                <BandHeading title="Spotify to Apple Music" />
                <div className="flex flex-col items-start gap-4 p-5 sm:p-6">
                    {running ? (
                        <p className="flex items-center gap-3 text-sm text-ink">
                            <DitherLoader size={16} label={null} />
                            Copying your library. A big one takes a few minutes, and you can leave this page.
                        </p>
                    ) : (
                        <p className="max-w-prose text-sm text-ink-muted">
                            {complete && snapshot?.completed_at
                                ? `Copied ${new Date(snapshot.completed_at).toLocaleString()}. Taking a new one replaces it.`
                                : 'First copy your saved songs, albums, followed artists and playlists here. Nothing on Spotify changes. Then add them to Apple Music from the Rewind app on your iPhone, under Settings.'}
                        </p>
                    )}

                    {snapshot?.status === 'failed' && <p className="text-sm text-red-600">{snapshot.error}</p>}

                    {!connected || !has_scopes ? (
                        <a href="/connections/spotify/redirect" className={`border border-rule ${BUTTON_PRIMARY}`}>
                            {connected ? 'Reconnect Spotify to allow library access' : 'Connect Spotify'}
                        </a>
                    ) : (
                        <div className="flex flex-wrap border border-rule">
                            <Button
                                onClick={() => router.post('/library/snapshot', {}, during('take'))}
                                busy={busy === 'take'}
                                disabled={running || busy !== null}
                            >
                                {snapshot ? 'Take a new snapshot' : 'Take snapshot'}
                            </Button>
                        </div>
                    )}

                    {snapshot && !running && (
                        <Button
                            variant="danger"
                            className="border border-rule"
                            onClick={() => router.delete('/library/snapshot', during('discard'))}
                            busy={busy === 'discard'}
                            disabled={busy !== null}
                        >
                            Discard snapshot
                        </Button>
                    )}
                </div>
            </SectionBand>

            {complete && (
                <>
                    <SectionBand label="Totals">
                        <MetricGrid
                            metrics={[
                                { label: 'Saved songs', value: count('saved_track').toLocaleString() },
                                { label: 'Albums', value: count('saved_album').toLocaleString() },
                                { label: 'Artists', value: count('followed_artist').toLocaleString() },
                                { label: 'Playlists', value: playlists.length.toLocaleString() },
                            ]}
                        />
                    </SectionBand>

                    <SectionBand label="Playlists">
                        <BandHeading
                            title="Playlists"
                            note={
                                withoutIsrc > 0
                                    ? `${withoutIsrc.toLocaleString()} songs have no ISRC code and may be harder to match`
                                    : undefined
                            }
                        />
                        {playlists.length === 0 ? (
                            <EmptyBand title="No playlists found." />
                        ) : (
                            <PagedSection items={playlists} noun="playlists">
                                {(page) => (
                                    <ul className="divide-y divide-rule/15">
                                        {page.map((playlist) => (
                                            <li
                                                key={playlist.id}
                                                className="flex flex-col gap-1 px-5 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4 sm:px-6"
                                            >
                                                <span className="min-w-0 truncate text-sm text-ink">
                                                    {playlist.name}
                                                </span>
                                                <span className="shrink-0 font-mono text-xs text-ink-muted">
                                                    {playlist.readable
                                                        ? `${playlist.copied.toLocaleString()} songs`
                                                        : 'Not yours, so Spotify hides its songs'}
                                                </span>
                                            </li>
                                        ))}
                                    </ul>
                                )}
                            </PagedSection>
                        )}
                    </SectionBand>
                </>
            )}

            <AppleUpload upload={apple} canAdd={can_add} connected={connected} />
        </>
    );
}

Library.layout = AppLayout;
