import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import type { LibraryOwner, PlaySummary, SharedUser, TrackPlays, YearPlays } from '../types/rewind';
import { formatDate, formatDurationMs, formatPlays } from '../types/rewind';
import { LINK_WASH, MusicLink, albumHref, trackHref } from './MusicLinks';
import SectionBand from './SectionBand';
import TrackArtwork from './TrackArtwork';

export interface Crumb {
    label: string;
    href?: string;
}

/** The strip under the header that says whose library this is and where in it the page sits. */
export function Breadcrumbs({ owner, trail }: { owner: LibraryOwner; trail: Crumb[] }) {
    const viewer = usePage<{ auth?: { user: SharedUser | null } }>().props.auth?.user ?? null;
    const home = viewer?.username === owner.username ? '/dashboard' : `/user/${owner.username}`;

    return (
        <nav aria-label="Breadcrumb" className="border-b border-rule bg-paper px-4 py-3 text-sm text-ink sm:px-5">
            <ol className="flex flex-wrap items-center gap-x-2 gap-y-1">
                <li>
                    <Link href={home} className={`font-mono text-xs text-accent ${LINK_WASH}`}>
                        @{owner.username}
                    </Link>
                </li>
                {trail.map((crumb, index) => (
                    <li key={index} className="flex min-w-0 items-center gap-2">
                        <span aria-hidden="true" className="text-ink-subtle">
                            →
                        </span>
                        {crumb.href ? (
                            <Link href={crumb.href} className={`truncate font-medium text-ink ${LINK_WASH}`}>
                                {crumb.label}
                            </Link>
                        ) : (
                            <span aria-current="page" className="truncate text-ink-muted">
                                {crumb.label}
                            </span>
                        )}
                    </li>
                ))}
            </ol>
        </nav>
    );
}

export interface Stat {
    label: string;
    value: string;
    accent?: boolean;
}

// The same rules as the Overview cells: a 2×2 block on phones, one row of four from `sm` up.
const STAT_RULES = [
    'border-b border-rule sm:border-b-0',
    'border-b border-l border-rule sm:border-b-0 sm:border-l-0',
    '',
    'border-l border-rule sm:border-l-0',
];

/** The title block and four headline numbers that open an artist, album or track page. */
export function LibraryHeader({
    kind,
    title,
    byline,
    summary,
    stats,
}: {
    kind: string;
    title: string;
    byline?: ReactNode;
    summary: PlaySummary;
    stats: Stat[];
}) {
    return (
        <SectionBand label={kind}>
            <div className="flex items-center gap-4 border-b border-rule p-5 sm:gap-5 sm:p-6">
                {summary.artwork_url && <TrackArtwork src={summary.artwork_url} alt={title} size="lg" />}
                <div className="min-w-0">
                    <p className="font-mono text-xs text-accent uppercase">{kind}</p>
                    <h1 className="mt-1 text-2xl font-medium tracking-tight wrap-anywhere text-ink sm:text-3xl">
                        {title}
                    </h1>
                    {byline && <p className="mt-1 text-sm wrap-anywhere text-ink-muted">{byline}</p>}
                    <p className="mt-2 font-mono text-xs text-ink-muted">
                        First played {formatDate(summary.first_played_at)} · last {formatDate(summary.last_played_at)}
                    </p>
                </div>
            </div>
            <dl className="grid grow grid-cols-2 sm:grid-cols-4 sm:divide-x sm:divide-rule">
                {stats.map((stat, index) => (
                    <div key={stat.label} className={`flex flex-col justify-between p-5 sm:p-6 ${STAT_RULES[index]}`}>
                        <dt className={`font-mono text-xs uppercase ${stat.accent ? 'text-accent' : 'text-ink-muted'}`}>
                            {stat.label}
                        </dt>
                        <dd
                            className={`mt-6 text-3xl font-normal tracking-tight tabular-nums sm:text-4xl ${
                                stat.accent ? 'text-accent' : 'text-ink'
                            }`}
                        >
                            {stat.value}
                        </dd>
                    </div>
                ))}
            </dl>
        </SectionBand>
    );
}

/** Plays per calendar year as a bar chart, with the quiet years in between left in so gaps show. */
export function YearChart({
    years,
    selectedYear = null,
    yearHref,
}: {
    years: YearPlays[];
    selectedYear?: number | null;
    yearHref?: (year: number | null) => string;
}) {
    if (years.length === 0) {
        return null;
    }

    const byYear = new Map(years.map((entry) => [Number(entry.year), entry.plays]));
    const first = Number(years[0].year);
    const last = Math.max(Number(years[years.length - 1].year), new Date().getFullYear());
    const span = Array.from({ length: last - first + 1 }, (_, index) => first + index);
    const peak = Math.max(...years.map((entry) => entry.plays));

    return (
        <SectionBand label="By year">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-rule px-5 py-3 sm:px-6">
                <h2 className="text-base font-medium text-ink">
                    Plays by year
                    {selectedYear !== null && (
                        <span className="ml-2 font-mono text-xs font-normal text-accent">{selectedYear}</span>
                    )}
                </h2>
                <div className="flex items-center gap-3">
                    {yearHref && selectedYear !== null ? (
                        <Link
                            href={yearHref(null)}
                            preserveScroll
                            className="border border-rule px-2 py-0.5 font-mono text-xs text-ink uppercase transition-colors hover:border-accent hover:bg-brand-soft hover:text-accent focus-visible:border-accent focus-visible:bg-brand-soft focus-visible:text-accent focus-visible:outline-none"
                        >
                            All years
                        </Link>
                    ) : (
                        <span className="font-mono text-xs text-ink-muted uppercase">
                            {yearHref ? 'Select a year' : 'Plays'}
                        </span>
                    )}
                </div>
            </div>
            <ol className="flex h-44 items-stretch gap-px px-5 pt-8 pb-4 sm:gap-1 sm:px-6">
                {span.map((year) => {
                    const plays = byYear.get(year) ?? 0;
                    const isSelected = selectedYear === year;
                    const isDimmed = selectedYear !== null && !isSelected;
                    const barClass = isDimmed
                        ? 'bg-ink-subtle/30 group-hover:bg-brand/70 group-focus-visible:bg-brand/70'
                        : 'bg-brand group-hover:bg-brand-hover group-focus-visible:bg-brand-hover';

                    const content = (
                        <>
                            <div aria-hidden="true" className="relative w-full grow border-b border-rule">
                                {plays > 0 && (
                                    <div
                                        className={`absolute inset-x-0 bottom-0 transition-colors ${barClass}`}
                                        style={{ height: `${Math.max(3, (plays / peak) * 100)}%` }}
                                    >
                                        <span
                                            className={`absolute inset-x-0 -top-4 text-center font-mono text-[10px] leading-none tabular-nums ${
                                                isSelected
                                                    ? 'font-bold text-accent'
                                                    : isDimmed
                                                      ? 'text-ink-muted group-hover:text-ink'
                                                      : 'text-ink'
                                            }`}
                                        >
                                            {plays}
                                        </span>
                                    </div>
                                )}
                            </div>
                            <span
                                aria-hidden="true"
                                className={`font-mono text-[10px] leading-none transition-colors ${
                                    isSelected
                                        ? 'font-bold text-accent'
                                        : 'text-ink-muted group-hover:text-accent group-focus-visible:text-accent'
                                }`}
                            >
                                <span className="max-lg:hidden">{year}</span>
                                {/* A long history has no room for every label on a phone, so every other one is dropped. */}
                                <span
                                    className={`lg:hidden ${!isSelected && span.length > 12 && (last - year) % 2 === 1 ? 'max-sm:invisible' : ''}`}
                                >
                                    ’{String(year).slice(2)}
                                </span>
                            </span>
                        </>
                    );

                    if (yearHref && plays > 0) {
                        return (
                            <li key={year} className="flex min-w-0 flex-1">
                                <Link
                                    href={yearHref(isSelected ? null : year)}
                                    preserveScroll
                                    aria-label={`${year}: ${formatPlays(plays)}${isSelected ? ', selected' : ''}`}
                                    aria-current={isSelected ? 'true' : undefined}
                                    className={`group flex min-w-0 flex-1 flex-col items-center gap-1.5 transition-colors focus-visible:outline-2 focus-visible:outline-accent ${
                                        isSelected ? 'bg-brand-tint' : 'hover:bg-brand-tint'
                                    }`}
                                >
                                    {content}
                                </Link>
                            </li>
                        );
                    }

                    return (
                        <li key={year} className="flex min-w-0 flex-1 flex-col items-center gap-1.5">
                            <span className="sr-only">
                                {year}: {formatPlays(plays)}
                            </span>
                            {content}
                        </li>
                    );
                })}
            </ol>
        </SectionBand>
    );
}

/** Tracks ranked by plays, each with a bar scaled to the most played. */
export function TrackChart({
    label,
    heading,
    tracks,
    total,
    username,
    artist,
    showAlbum = false,
}: {
    label: string;
    heading: string;
    tracks: TrackPlays[];
    /** How many distinct tracks there are, when the list may have been cut short. */
    total: number;
    username: string;
    artist: string;
    showAlbum?: boolean;
}) {
    const peak = tracks[0]?.plays ?? 1;

    return (
        <SectionBand label={label}>
            <div className="flex items-baseline justify-between border-b border-rule px-5 py-3 sm:px-6">
                <h2 className="text-base font-medium text-ink">
                    {heading}
                    {total > tracks.length && (
                        <span className="ml-2 font-mono text-xs font-normal text-ink-muted">
                            top {tracks.length} of {total.toLocaleString()}
                        </span>
                    )}
                </h2>
                <span className="font-mono text-xs text-ink-muted uppercase">Plays</span>
            </div>
            <ol className="divide-y divide-rule/15">
                {tracks.map((track, index) => (
                    <li
                        key={track.track_name}
                        className="group relative flex items-center justify-between gap-3 px-5 py-3 transition-colors hover:bg-brand-tint sm:px-6"
                    >
                        <div
                            aria-hidden="true"
                            className="absolute bottom-0 left-0 h-0.5 bg-brand"
                            style={{ width: `${(track.plays / peak) * 100}%` }}
                        />
                        <div className="flex min-w-0 items-center gap-3">
                            <span className="w-6 shrink-0 font-mono text-xs text-ink-subtle group-hover:text-accent">
                                {String(index + 1).padStart(2, '0')}
                            </span>
                            <div className="min-w-0">
                                <p className="truncate text-sm font-medium text-ink group-hover:text-accent">
                                    <MusicLink href={trackHref(username, artist, track.track_name)}>
                                        {track.track_name}
                                    </MusicLink>
                                </p>
                                {showAlbum && track.release_name && (
                                    <p className="truncate text-xs text-ink-muted">
                                        <MusicLink href={albumHref(username, artist, track.release_name)}>
                                            {track.release_name}
                                        </MusicLink>
                                    </p>
                                )}
                            </div>
                        </div>
                        <div className="flex shrink-0 items-center gap-4">
                            <span className="hidden font-mono text-xs text-ink-muted tabular-nums sm:inline">
                                {formatDurationMs(track.duration_ms)}
                            </span>
                            <span className="min-w-10 border border-accent bg-brand-soft px-2 py-0.5 text-center font-mono text-xs font-medium text-accent tabular-nums">
                                {track.plays}
                            </span>
                        </div>
                    </li>
                ))}
            </ol>
        </SectionBand>
    );
}
