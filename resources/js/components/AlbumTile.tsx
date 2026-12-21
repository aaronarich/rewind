import type { RankedAlbum } from '../types/rewind';
import { formatPlays } from '../types/rewind';
import { useArtworkLightbox } from './ArtworkLightbox';
import DitheredImage from './DitheredImage';
import { MusicLink, albumHref, artistHref } from './MusicLinks';
import { PagedSection } from './Paging';

// Rules are drawn on the cells, the same way the Overview columns draw theirs, so the two grids' dividers share
// one set of column edges. A gap would take its pixels out of the row first and shift every divider.
// The grid is two columns on phones and four from `sm` up, and each cell is told its place in both.
function cellRules(index: number, count: number): string {
    const phoneCells = count + (count % 2);
    const wideCells = count + ((4 - (count % 4)) % 4);

    return [
        'border-rule',
        index % 2 === 1 && 'max-sm:border-l',
        index < phoneCells - 2 && 'max-sm:border-b',
        index % 4 !== 3 && 'sm:border-r',
        index < wideCells - 4 && 'sm:border-b',
        // Padding past the end of the last two-column row would only add a blank row on a phone.
        index >= phoneCells && 'max-sm:hidden',
    ]
        .filter(Boolean)
        .join(' ');
}

/**
 * Album covers four to a row (two on phones), padded with blank cells so the last row's rules still line up.
 * Pass `pageSize` (a multiple of four) to show that many at a time with a pager underneath.
 */
export default function AlbumGrid({
    albums,
    username,
    ranked = false,
    pageSize,
}: {
    albums: RankedAlbum[];
    username: string;
    ranked?: boolean;
    pageSize?: number;
}) {
    return (
        <PagedSection items={albums} pageSize={pageSize ?? Math.max(albums.length, 1)} noun="albums">
            {(page, offset) => (
                <ul className="grid grid-cols-2 sm:grid-cols-4">
                    {page.map((album, index) => (
                        <AlbumTile
                            key={`${album.artist_name}-${album.release_name}`}
                            album={album}
                            username={username}
                            rank={ranked ? offset + index + 1 : undefined}
                            rules={cellRules(index, page.length)}
                        />
                    ))}
                    {Array.from({ length: (4 - (page.length % 4)) % 4 }, (_, index) => (
                        <li
                            key={`filler-${index}`}
                            aria-hidden="true"
                            className={`aspect-square bg-paper ${cellRules(page.length + index, page.length)}`}
                        />
                    ))}
                </ul>
            )}
        </PagedSection>
    );
}

function AlbumTile({
    album,
    username,
    rank,
    rules,
}: {
    album: RankedAlbum;
    username: string;
    rank?: number;
    rules: string;
}) {
    const plays = formatPlays(album.plays);
    const { open, lightbox } = useArtworkLightbox(
        album.artwork_url,
        album.release_name,
        `${album.artist_name} · ${plays}`,
    );

    return (
        <li className={`group relative aspect-square overflow-hidden bg-brand ${rules}`}>
            {album.artwork_url ? (
                <DitheredImage src={album.artwork_url} alt="" pixels={112} className="absolute inset-0 size-full" />
            ) : (
                <svg
                    aria-hidden="true"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    className="absolute top-1/2 left-1/2 size-1/3 -translate-x-1/2 -translate-y-[60%] text-white/70"
                >
                    <rect x="4" y="4" width="16" height="16" />
                    <circle cx="12" cy="12" r="4.5" />
                    <circle cx="12" cy="12" r="1" fill="currentColor" />
                </svg>
            )}
            {album.artwork_url && (
                <button
                    type="button"
                    aria-label={`View cover: ${album.release_name}`}
                    onClick={open}
                    className="absolute inset-0 cursor-zoom-in focus-visible:outline-2 focus-visible:outline-offset-[-3px] focus-visible:outline-white"
                />
            )}
            {/* The caption lets taps through to the cover button behind it; only its two links take them. */}
            <div className="pointer-events-none absolute inset-0 flex flex-col justify-end bg-linear-to-t from-black/85 via-black/25 via-55% to-transparent p-3 text-white sm:p-4">
                {rank !== undefined && (
                    <span className="font-mono text-xs text-white/70">{String(rank).padStart(2, '0')}</span>
                )}
                <p className="mt-1 line-clamp-2 text-sm leading-snug font-medium sm:text-base">
                    <MusicLink
                        href={albumHref(username, album.artist_name, album.release_name)}
                        className="pointer-events-auto hover:bg-brand! hover:text-white! focus-visible:bg-brand! focus-visible:text-white!"
                    >
                        {album.release_name}
                    </MusicLink>
                </p>
                <p className="mt-0.5 truncate text-xs text-white/85 sm:text-sm">
                    <MusicLink
                        href={artistHref(username, album.artist_name)}
                        className="pointer-events-auto hover:bg-brand! hover:text-white! focus-visible:bg-brand! focus-visible:text-white!"
                    >
                        {album.artist_name}
                    </MusicLink>
                </p>
                <p className="mt-1 font-mono text-xs text-white/85 tabular-nums">{plays}</p>
            </div>
            {lightbox}
        </li>
    );
}
