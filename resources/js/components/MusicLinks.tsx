import { Link } from '@inertiajs/react';
import type { InertiaLinkProps } from '@inertiajs/react';
import type { ReactNode } from 'react';

// Names go in the query string, not the path: "AC/DC" and "Either/Or" would otherwise read as extra path segments.
export function artistHref(username: string, artist: string, year?: number | string | null): string {
    const base = `/user/${username}/artist?name=${encodeURIComponent(artist)}`;
    return year != null ? `${base}&year=${encodeURIComponent(String(year))}` : base;
}

export function albumHref(username: string, artist: string, album: string): string {
    return `/user/${username}/album?artist=${encodeURIComponent(artist)}&name=${encodeURIComponent(album)}`;
}

export function trackHref(username: string, artist: string, track: string): string {
    return `/user/${username}/track?artist=${encodeURIComponent(artist)}&name=${encodeURIComponent(track)}`;
}

export const LINK_WASH =
    'box-decoration-clone -mx-1 px-1 py-0.5 transition-colors hover:bg-brand-soft hover:text-accent focus-visible:bg-brand-soft focus-visible:text-accent focus-visible:outline-none';

// A link someone rests on is fetched before they click, so most of the library opens at once. The copy counts
// as fresh for ten seconds; for the rest of a minute it is still shown at once but refreshed behind the click.
// Prefetches are ordinary page requests; the library routes' rate limit has room for a hovering mouse.
export const PREFETCH = { prefetch: true, cacheFor: ['10s', '1m'] } satisfies Pick<
    InertiaLinkProps,
    'prefetch' | 'cacheFor'
>;

export function MusicLink({
    href,
    children,
    className = '',
}: {
    href: string;
    children: ReactNode;
    className?: string;
}) {
    return (
        <Link href={href} {...PREFETCH} className={`${LINK_WASH} ${className}`}>
            {children}
        </Link>
    );
}

/** A track title over its artist and album, each a link to its own page in `username`'s library. */
export function TrackLine({
    username,
    artist,
    track,
    release,
}: {
    username: string;
    artist: string;
    track: string;
    release?: string | null;
}) {
    return (
        <div className="min-w-0">
            <p className="truncate text-sm font-medium text-ink">
                <MusicLink href={trackHref(username, artist, track)}>{track}</MusicLink>
            </p>
            <p className="truncate text-xs text-ink-muted">
                <MusicLink href={artistHref(username, artist)}>{artist}</MusicLink>
                {release && (
                    <>
                        {' — '}
                        <MusicLink href={albumHref(username, artist, release)}>{release}</MusicLink>
                    </>
                )}
            </p>
        </div>
    );
}
