import { Head } from '@inertiajs/react';
import { Fragment } from 'react';
import { BandHeading } from '../components/Controls';
import { Breadcrumbs, LibraryHeader, YearChart } from '../components/LibraryParts';
import { PlayList } from '../components/ListenList';
import { MusicLink, albumHref, artistHref } from '../components/MusicLinks';
import { PagedSection } from '../components/Paging';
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
        <>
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
                <BandHeading
                    title="Every play"
                    note={
                        summary.plays > report.recent.length
                            ? `latest ${report.recent.length} of ${summary.plays.toLocaleString()}`
                            : undefined
                    }
                >
                    Source
                </BandHeading>
                <PagedSection items={report.recent} noun="plays">
                    {(page) => <PlayList listens={page} username={owner.username} />}
                </PagedSection>
            </SectionBand>
        </>
    );
}

Track.layout = AppLayout;
