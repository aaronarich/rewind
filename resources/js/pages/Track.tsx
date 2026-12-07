import { Head } from '@inertiajs/react';
import { Fragment } from 'react';
import { Breadcrumbs, LibraryHeader, YearChart } from '../components/LibraryParts';
import ListenList from '../components/ListenList';
import { MusicLink, albumHref, artistHref } from '../components/MusicLinks';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';
import type { LibraryOwner, TrackReport } from '../types/rewind';
import { formatDate, formatDurationMs, formatHours } from '../types/rewind';

interface Props {
    owner: LibraryOwner;
    artist: string;
    track: string;
    report: TrackReport;
}

export default function Track({ owner, artist, track, report }: Props) {
    const { summary } = report;
    const artistPage = artistHref(owner.username, artist);

    return (
        <AppLayout>
            <Head title={`${track} by ${artist} — @${owner.username} — Rewind`} />

            <Breadcrumbs owner={owner} trail={[{ label: artist, href: artistPage }, { label: track }]} />

            <LibraryHeader
                kind="Track"
                title={track}
                byline={
                    <>
                        by{' '}
                        <MusicLink href={artistPage} className="font-medium text-ink">
                            {artist}
                        </MusicLink>
                        {report.albums.length > 0 && ' · on '}
                        {report.albums.map((album, index) => (
                            <Fragment key={album.release_name}>
                                {index > 0 && ', '}
                                <MusicLink
                                    href={albumHref(owner.username, artist, album.release_name)}
                                    className="font-medium text-ink"
                                >
                                    {album.release_name}
                                </MusicLink>
                            </Fragment>
                        ))}
                    </>
                }
                summary={summary}
                stats={[
                    { label: 'Scrobbles', value: summary.plays.toLocaleString() },
                    { label: 'Track length', value: formatDurationMs(summary.duration_ms) },
                    { label: 'First played', value: formatDate(summary.first_played_at) },
                    { label: 'Listening time', value: formatHours(summary.listening_ms), accent: true },
                ]}
            />

            <YearChart years={report.years} />

            <SectionBand label="Plays" last>
                <div className="flex items-baseline justify-between border-b border-rule px-5 py-3 sm:px-6">
                    <h2 className="text-base font-medium text-ink">
                        Every play
                        {summary.plays > report.recent.length && (
                            <span className="ml-2 font-mono text-xs font-normal text-ink-muted">
                                latest {report.recent.length} of {summary.plays.toLocaleString()}
                            </span>
                        )}
                    </h2>
                </div>
                <ListenList listens={report.recent} username={owner.username} timestamps="full" />
            </SectionBand>
        </AppLayout>
    );
}
