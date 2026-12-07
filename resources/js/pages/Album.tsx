import { Head } from '@inertiajs/react';
import { Breadcrumbs, LibraryHeader, TrackChart, YearChart } from '../components/LibraryParts';
import ListenList from '../components/ListenList';
import { MusicLink, artistHref } from '../components/MusicLinks';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';
import type { AlbumReport, LibraryOwner } from '../types/rewind';
import { formatDate, formatHours } from '../types/rewind';

interface Props {
    owner: LibraryOwner;
    artist: string;
    album: string;
    report: AlbumReport;
}

export default function Album({ owner, artist, album, report }: Props) {
    const { summary } = report;
    const artistPage = artistHref(owner.username, artist);

    return (
        <AppLayout>
            <Head title={`${album} by ${artist} — @${owner.username} — Rewind`} />

            <Breadcrumbs owner={owner} trail={[{ label: artist, href: artistPage }, { label: album }]} />

            <LibraryHeader
                kind="Album"
                title={album}
                byline={
                    <>
                        by{' '}
                        <MusicLink href={artistPage} className="font-medium text-ink">
                            {artist}
                        </MusicLink>
                    </>
                }
                summary={summary}
                stats={[
                    { label: 'Scrobbles', value: summary.plays.toLocaleString() },
                    { label: 'Tracks played', value: summary.tracks.toLocaleString() },
                    { label: 'First played', value: formatDate(summary.first_played_at) },
                    { label: 'Listening time', value: formatHours(summary.listening_ms), accent: true },
                ]}
            />

            <YearChart years={report.years} />

            <TrackChart
                label="Tracks"
                heading="Tracks"
                tracks={report.tracks}
                total={summary.tracks}
                username={owner.username}
                artist={artist}
            />

            <SectionBand label="Recent" last>
                <div className="border-b border-rule px-5 py-3 sm:px-6">
                    <h2 className="text-base font-medium text-ink">Recent scrobbles</h2>
                </div>
                <ListenList listens={report.recent} username={owner.username} />
            </SectionBand>
        </AppLayout>
    );
}
