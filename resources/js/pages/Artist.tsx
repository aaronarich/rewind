import { Head } from '@inertiajs/react';
import AlbumGrid from '../components/AlbumTile';
import { BandHeading } from '../components/Controls';
import { Breadcrumbs, LibraryHeader, TrackChart, YearChart } from '../components/LibraryParts';
import ListenList from '../components/ListenList';
import { artistHref } from '../components/MusicLinks';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';
import type { ArtistReport, LibraryOwner } from '../types/rewind';
import { formatHours } from '../types/rewind';

interface Props {
    owner: LibraryOwner;
    artist: string;
    year: number | null;
    report: ArtistReport;
}

export default function Artist({ owner, artist, year, report }: Props) {
    const { summary } = report;
    const trail = year
        ? [{ label: artist, href: artistHref(owner.username, artist) }, { label: String(year) }]
        : [{ label: artist }];

    return (
        <>
            <Head
                title={
                    year
                        ? `${artist} (${year}) — @${owner.username} — Rewind`
                        : `${artist} — @${owner.username} — Rewind`
                }
            />

            <Breadcrumbs owner={owner} trail={trail} />

            <LibraryHeader
                kind={year ? `Artist · ${year}` : 'Artist'}
                title={artist}
                summary={{ ...summary, artwork_url: report.albums[0]?.artwork_url ?? null }}
                stats={[
                    { label: 'Scrobbles', value: summary.plays.toLocaleString() },
                    { label: 'Tracks', value: summary.tracks.toLocaleString() },
                    { label: 'Albums', value: summary.albums.toLocaleString() },
                    { label: 'Listening time', value: formatHours(summary.listening_ms), accent: true },
                ]}
            />

            <YearChart
                years={report.years}
                selectedYear={year}
                yearHref={(nextYear) => artistHref(owner.username, artist, nextYear)}
            />

            <TrackChart
                label="Tracks"
                heading={year ? `Top tracks in ${year}` : 'Top tracks'}
                tracks={report.tracks}
                total={summary.tracks}
                username={owner.username}
                artist={artist}
                showAlbum
            />

            {report.albums.length > 0 && (
                <SectionBand label="Albums">
                    <BandHeading
                        title={year ? `Albums in ${year}` : 'Albums'}
                        note={report.albums.length > 8 ? report.albums.length.toLocaleString() : undefined}
                    >
                        Plays
                    </BandHeading>
                    <AlbumGrid albums={report.albums} username={owner.username} ranked pageSize={8} />
                </SectionBand>
            )}

            <SectionBand label="Recent" last>
                <BandHeading title={year ? `Recent scrobbles in ${year}` : 'Recent scrobbles'} />
                <ListenList listens={report.recent} username={owner.username} />
            </SectionBand>
        </>
    );
}

Artist.layout = AppLayout;
