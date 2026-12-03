import { Head } from '@inertiajs/react';
import AlbumGrid from '../components/AlbumTile';
import { Breadcrumbs, LibraryHeader, TrackChart, YearChart } from '../components/LibraryParts';
import ListenList from '../components/ListenList';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';
import type { ArtistReport, LibraryOwner } from '../types/rewind';
import { formatHours } from '../types/rewind';

interface Props {
    owner: LibraryOwner;
    artist: string;
    report: ArtistReport;
}

export default function Artist({ owner, artist, report }: Props) {
    const { summary } = report;

    return (
        <AppLayout>
            <Head title={`${artist} — @${owner.username} — Rewind`} />

            <Breadcrumbs owner={owner} trail={[{ label: artist }]} />

            <LibraryHeader
                kind="Artist"
                title={artist}
                summary={{ ...summary, artwork_url: report.albums[0]?.artwork_url ?? null }}
                stats={[
                    { label: 'Scrobbles', value: summary.plays.toLocaleString() },
                    { label: 'Tracks', value: summary.tracks.toLocaleString() },
                    { label: 'Albums', value: summary.albums.toLocaleString() },
                    { label: 'Listening time', value: formatHours(summary.listening_ms), accent: true },
                ]}
            />

            <YearChart years={report.years} />

            <TrackChart
                label="Tracks"
                heading="Top tracks"
                tracks={report.tracks}
                total={summary.tracks}
                username={owner.username}
                artist={artist}
                showAlbum
            />

            {report.albums.length > 0 && (
                <SectionBand label="Albums">
                    <div className="border-b border-rule px-5 py-3 sm:px-6">
                        <h2 className="text-base font-medium text-ink">Albums</h2>
                    </div>
                    <AlbumGrid albums={report.albums} username={owner.username} />
                </SectionBand>
            )}

            <SectionBand label="Recent" last>
                <div className="border-b border-rule px-5 py-3 sm:px-6">
                    <h2 className="text-base font-medium text-ink">Recent scrobbles</h2>
                </div>
                <ListenList listens={report.recent} username={owner.username} />
            </SectionBand>
        </AppLayout>
    );
}
