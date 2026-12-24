import { router } from '@inertiajs/react';
import { useState } from 'react';
import { BandHeading, Button, MetricGrid, BUTTON_PRIMARY } from './Controls';
import { DitherLoader, EmptyBand } from './Dither';
import { PagedSection } from './Paging';
import SectionBand from './SectionBand';

/** The Apple Music library the iPhone app uploaded, and how far it has got on its way into Spotify. */
export interface AppleUploadProps {
    snapshot: {
        transfer_status: 'matching' | 'matched' | 'adding' | 'added' | 'failed' | null;
        transfer_note: string | null;
        transfer_resumes_at: string | null;
        completed_at: string | null;
    };
    working: boolean;
    counts: { kind: string; total: number; looked_up: number; found: number; added: number }[];
    playlists: { id: number; name: string; total: number; found: number; added: number }[];
    missing: { kind: string; name: string; artist_name: string | null }[];
}

const KINDS: Record<string, string> = {
    saved_track: 'Song',
    saved_album: 'Album',
    followed_artist: 'Artist',
};

export default function AppleUpload({
    upload,
    canAdd,
    connected,
}: {
    upload: AppleUploadProps | null;
    canAdd: boolean;
    connected: boolean;
}) {
    const [busy, setBusy] = useState<'matches' | 'additions' | 'discard' | null>(null);
    const during = (action: 'matches' | 'additions' | 'discard') => ({
        preserveScroll: true,
        onStart: () => setBusy(action),
        onFinish: () => setBusy(null),
    });

    if (!upload) {
        return (
            <SectionBand label="To Spotify" last>
                <BandHeading title="Apple Music to Spotify" />
                <EmptyBand title="Nothing uploaded from Apple Music yet.">
                    On your iPhone, open the Rewind app, then Settings, then Send Apple Music Library.
                </EmptyBand>
            </SectionBand>
        );
    }

    const { snapshot, working, counts, playlists, missing } = upload;
    const sum = (field: 'total' | 'looked_up' | 'found' | 'added') =>
        counts.reduce((total, row) => total + row[field], 0);
    const of = (kind: string) => counts.find((row) => row.kind === kind)?.total ?? 0;
    const total = sum('total');
    const lookedUp = sum('looked_up');
    const found = sum('found');
    const added = sum('added');
    const matched = total > 0 && lookedUp === total;
    const done = matched && added >= found;
    const resumes = snapshot.transfer_resumes_at ? new Date(snapshot.transfer_resumes_at) : null;

    const summary = () => {
        if (working) {
            return snapshot.transfer_status === 'adding'
                ? `Adding to Spotify: ${added.toLocaleString()} of ${found.toLocaleString()}.`
                : `Looking up on Spotify: ${lookedUp.toLocaleString()} of ${total.toLocaleString()}.`;
        }
        if (total === 0) {
            return 'The upload was empty.';
        }
        if (done) {
            return `Done. ${added.toLocaleString()} of ${total.toLocaleString()} items are in Spotify.`;
        }
        if (matched) {
            const sofar =
                added === 0 ? 'Nothing has been added yet.' : `${added.toLocaleString()} are in Spotify so far.`;

            return `Found ${found.toLocaleString()} of ${total.toLocaleString()} items. ${sofar}`;
        }

        return lookedUp === 0
            ? 'Uploaded. Rewind will look for each item on Spotify before adding anything.'
            : `Looked up ${lookedUp.toLocaleString()} of ${total.toLocaleString()} so far.`;
    };

    return (
        <>
            <SectionBand label="To Spotify">
                <BandHeading
                    title="Apple Music to Spotify"
                    note={snapshot.completed_at ? `uploaded ${new Date(snapshot.completed_at).toLocaleString()}` : ''}
                />
                <MetricGrid
                    metrics={[
                        { label: 'Songs', value: of('saved_track').toLocaleString() },
                        { label: 'Albums', value: of('saved_album').toLocaleString() },
                        { label: 'Artists', value: of('followed_artist').toLocaleString() },
                        { label: 'Playlists', value: playlists.length.toLocaleString() },
                    ]}
                />
                <div className="flex flex-col items-start gap-4 border-t border-rule p-5 sm:p-6">
                    <p className="flex items-center gap-3 text-sm text-ink" role="status">
                        {working && <DitherLoader size={16} label={null} />}
                        {summary()}
                    </p>

                    {snapshot.transfer_note && (
                        <p className={`text-sm ${snapshot.transfer_status === 'failed' ? 'text-red-600' : 'text-ink'}`}>
                            {snapshot.transfer_note}
                            {resumes && ` It carries on at ${resumes.toLocaleTimeString([], { timeStyle: 'short' })}.`}
                        </p>
                    )}

                    {!canAdd ? (
                        <a href="/connections/spotify/redirect" className={`border border-rule ${BUTTON_PRIMARY}`}>
                            {connected ? 'Reconnect Spotify to allow adding to your library' : 'Connect Spotify'}
                        </a>
                    ) : (
                        !working &&
                        !done &&
                        total > 0 && (
                            <div className="flex flex-wrap border border-rule">
                                <Button
                                    onClick={() =>
                                        router.post(
                                            matched ? '/library/apple/additions' : '/library/apple/matches',
                                            {},
                                            during(matched ? 'additions' : 'matches'),
                                        )
                                    }
                                    busy={busy === 'matches' || busy === 'additions'}
                                    disabled={busy !== null}
                                >
                                    {matched ? 'Add to Spotify' : 'Find on Spotify'}
                                </Button>
                            </div>
                        )
                    )}

                    <Button
                        variant="danger"
                        className="border border-rule"
                        onClick={() => router.delete('/library/apple', during('discard'))}
                        busy={busy === 'discard'}
                        disabled={busy !== null}
                    >
                        Discard upload
                    </Button>
                    {added > 0 && (
                        <p className="max-w-prose text-xs text-ink-muted">
                            Discarding also forgets what was added, so a later upload would add it all again.
                        </p>
                    )}
                </div>
            </SectionBand>

            <SectionBand label="Apple playlists" last={missing.length === 0}>
                <BandHeading title="Apple Music playlists" />
                {playlists.length === 0 ? (
                    <EmptyBand title="No playlists in this upload." compact />
                ) : (
                    <PagedSection items={playlists} noun="playlists">
                        {(page) => (
                            <ul className="divide-y divide-rule/15">
                                {page.map((playlist) => (
                                    <li
                                        key={playlist.id}
                                        className="flex flex-col gap-1 px-5 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4 sm:px-6"
                                    >
                                        <span className="min-w-0 truncate text-sm text-ink">{playlist.name}</span>
                                        <span className="shrink-0 font-mono text-xs text-ink-muted">
                                            {playlist.added > 0
                                                ? `${playlist.added.toLocaleString()} of ${playlist.total.toLocaleString()} added`
                                                : matched
                                                  ? `${playlist.found.toLocaleString()} of ${playlist.total.toLocaleString()} found`
                                                  : `${playlist.total.toLocaleString()} songs`}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </PagedSection>
                )}
            </SectionBand>

            {missing.length > 0 && (
                <SectionBand label="Not found" last>
                    <BandHeading
                        title="Not found on Spotify"
                        note={`${missing.length.toLocaleString()} to add by hand`}
                    />
                    <PagedSection items={missing} noun="items">
                        {(page) => (
                            <ul className="divide-y divide-rule/15">
                                {page.map((item) => (
                                    <li
                                        key={`${item.kind}:${item.name}:${item.artist_name ?? ''}`}
                                        className="flex items-center justify-between gap-4 px-5 py-3 sm:px-6"
                                    >
                                        <span className="min-w-0 truncate text-sm text-ink">
                                            {item.name}
                                            {item.artist_name && (
                                                <span className="text-ink-muted"> · {item.artist_name}</span>
                                            )}
                                        </span>
                                        <span className="shrink-0 font-mono text-xs text-ink-muted uppercase">
                                            {KINDS[item.kind] ?? item.kind}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </PagedSection>
                </SectionBand>
            )}
        </>
    );
}
