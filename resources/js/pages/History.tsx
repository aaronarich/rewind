import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import ListenList from '../components/ListenList';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';
import type { ListenItem, SharedUser } from '../types/rewind';

interface Period {
    year: number;
    month: number | null;
    day: number | null;
}

interface Props {
    listens: ListenItem[];
    search: string;
    period: Period | null;
    first_listen_at: string | null;
    page: number;
    per_page: number;
    total: number;
    has_more: boolean;
}

const MONTHS = Array.from({ length: 12 }, (_, index) =>
    new Date(2000, index, 1).toLocaleDateString(undefined, { month: 'long' }),
);

function daysIn(year: number, month: number): number {
    return new Date(year, month, 0).getDate();
}

function describe(period: Period): string {
    if (period.month === null) {
        return String(period.year);
    }

    return new Date(period.year, period.month - 1, period.day ?? 1).toLocaleDateString(undefined, {
        day: period.day === null ? undefined : 'numeric',
        month: 'long',
        year: 'numeric',
    });
}

/** The year, month or day before or after this one. */
function shift(period: Period, step: -1 | 1): Period {
    if (period.month === null) {
        return { ...period, year: period.year + step };
    }

    const date =
        period.day === null
            ? new Date(period.year, period.month - 1 + step, 1)
            : new Date(period.year, period.month - 1, period.day + step);

    return {
        year: date.getFullYear(),
        month: date.getMonth() + 1,
        day: period.day === null ? null : date.getDate(),
    };
}

const SELECT =
    'min-h-11 min-w-0 cursor-pointer bg-paper px-3 py-2.5 font-mono text-xs text-ink transition-colors hover:bg-brand-tint focus:bg-brand-tint focus:outline-none disabled:cursor-not-allowed disabled:text-ink-subtle disabled:hover:bg-paper sm:min-h-0';
const STEP =
    'min-h-11 cursor-pointer bg-paper px-4 py-2.5 font-mono text-xs text-ink transition-colors hover:bg-brand hover:text-white sm:min-h-0';

export default function History({ listens, search, period, first_listen_at, page, per_page, total, has_more }: Props) {
    const username = usePage<{ auth: { user: SharedUser } }>().props.auth.user.username;
    const [query, setQuery] = useState(search);

    function visit(next: { q?: string; period?: Period | null; page?: number }, preserveScroll = false) {
        const nextPeriod = next.period === undefined ? period : next.period;
        const q = next.q === undefined ? search : next.q;

        router.get(
            '/history',
            {
                q: q || undefined,
                year: nextPeriod?.year,
                month: nextPeriod?.month ?? undefined,
                day: nextPeriod?.day ?? undefined,
                // Days start at the viewer's midnight, not UTC's.
                tz: nextPeriod ? Intl.DateTimeFormat().resolvedOptions().timeZone : undefined,
                page: next.page ?? 1,
            },
            { preserveState: true, preserveScroll },
        );
    }

    function submitSearch(event: React.FormEvent) {
        event.preventDefault();
        visit({ q: query });
    }

    function clearSearch() {
        setQuery('');
        visit({ q: '' });
    }

    function selectYear(value: string) {
        if (!value) {
            return visit({ period: null });
        }
        const year = Number(value);
        const month = period?.month ?? null;
        const day = period?.day ?? null;

        // 29 February only exists in some years.
        visit({ period: { year, month, day: month && day ? Math.min(day, daysIn(year, month)) : null } });
    }

    function selectMonth(value: string) {
        if (!period) {
            return;
        }
        const month = value ? Number(value) : null;
        const day = month && period.day ? Math.min(period.day, daysIn(period.year, month)) : null;

        visit({ period: { year: period.year, month, day } });
    }

    function selectDay(value: string) {
        if (period?.month) {
            visit({ period: { ...period, day: value ? Number(value) : null } });
        }
    }

    function removeListen(id: number) {
        router.delete(`/listens/${id}`, { preserveScroll: true });
    }

    const thisYear = new Date().getFullYear();
    const firstYear = Math.min(
        first_listen_at ? new Date(first_listen_at).getFullYear() : thisYear,
        period?.year ?? thisYear,
    );
    const years = Array.from({ length: thisYear - firstYear + 1 }, (_, index) => thisYear - index);
    const days = period?.month ? daysIn(period.year, period.month) : 0;

    const totalPages = Math.max(1, Math.ceil(total / per_page));
    const startIndex = total === 0 ? 0 : (page - 1) * per_page + 1;
    const endIndex = Math.min(total, page * per_page);
    const filtered = search !== '' || period !== null;

    return (
        <AppLayout>
            <Head title="History — Rewind" />

            {/* Sub-header strip with integrated flush search */}
            <div className="flex flex-wrap items-stretch justify-between border-b border-rule bg-paper">
                <div className="flex items-center px-4 py-3 text-sm text-ink sm:px-5">
                    Listening history —{' '}
                    <span className="ml-1.5 font-mono text-xs text-accent tabular-nums" aria-live="polite">
                        {total.toLocaleString()} {total === 1 ? 'scrobble' : 'scrobbles'}
                        {period ? ` in ${describe(period)}` : ''}
                        {search ? ` matching "${search}"` : ''}
                    </span>
                </div>

                <form
                    onSubmit={submitSearch}
                    className="flex w-full items-stretch border-t border-rule sm:w-auto sm:border-t-0 sm:border-l"
                >
                    <input
                        type="search"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Search artist, track, or album..."
                        aria-label="Search artist, track, or album"
                        className="min-w-0 grow appearance-none bg-paper px-4 py-2.5 text-sm text-ink placeholder-ink-subtle focus:bg-brand-tint focus:outline-none sm:w-72"
                    />
                    <button
                        type="submit"
                        className="shrink-0 cursor-pointer border-l border-rule bg-brand px-5 py-2.5 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                    >
                        Search
                    </button>
                    {search && (
                        <button
                            type="button"
                            onClick={clearSearch}
                            className="shrink-0 cursor-pointer border-l border-rule bg-paper px-4 py-2.5 text-sm text-ink transition-colors hover:bg-ink hover:text-paper"
                        >
                            Clear
                        </button>
                    )}
                </form>
            </div>

            {/* Date strip: narrow the archive to a year, then a month, then a day */}
            <div
                role="group"
                aria-label="Filter by date"
                className="flex flex-wrap items-stretch border-b border-rule bg-paper"
            >
                <span
                    aria-hidden="true"
                    className="hidden items-center border-r border-rule px-5 font-mono text-xs text-ink-muted uppercase sm:flex"
                >
                    Date
                </span>
                <div className="grid grow grid-cols-3 divide-x divide-rule sm:flex sm:grow-0 sm:border-r sm:border-rule">
                    <select
                        aria-label="Year"
                        value={period?.year ?? ''}
                        onChange={(event) => selectYear(event.target.value)}
                        className={SELECT}
                    >
                        <option value="">All years</option>
                        {years.map((year) => (
                            <option key={year} value={year}>
                                {year}
                            </option>
                        ))}
                    </select>
                    <select
                        aria-label="Month"
                        value={period?.month ?? ''}
                        disabled={!period}
                        onChange={(event) => selectMonth(event.target.value)}
                        className={SELECT}
                    >
                        <option value="">All months</option>
                        {MONTHS.map((name, index) => (
                            <option key={name} value={index + 1}>
                                {name}
                            </option>
                        ))}
                    </select>
                    <select
                        aria-label="Day"
                        value={period?.day ?? ''}
                        disabled={!period?.month}
                        onChange={(event) => selectDay(event.target.value)}
                        className={SELECT}
                    >
                        <option value="">All days</option>
                        {Array.from({ length: days }, (_, index) => (
                            <option key={index + 1} value={index + 1}>
                                {index + 1}
                            </option>
                        ))}
                    </select>
                </div>
                {period && (
                    <div className="grid w-full grid-cols-3 divide-x divide-rule border-t border-rule sm:flex sm:w-auto sm:border-t-0 sm:border-r">
                        <button
                            type="button"
                            onClick={() => visit({ period: shift(period, -1) })}
                            aria-label={`Earlier: ${describe(shift(period, -1))}`}
                            className={STEP}
                        >
                            ← Earlier
                        </button>
                        <button
                            type="button"
                            onClick={() => visit({ period: shift(period, 1) })}
                            aria-label={`Later: ${describe(shift(period, 1))}`}
                            className={STEP}
                        >
                            Later →
                        </button>
                        <button type="button" onClick={() => visit({ period: null })} className={STEP}>
                            All dates
                        </button>
                    </div>
                )}
            </div>

            <SectionBand label="Archive" last>
                {listens.length === 0 ? (
                    <div className="flex grow flex-col items-center justify-center p-12 text-center text-sm text-ink-muted">
                        <p>{filtered ? 'No scrobbles matched these filters.' : 'No scrobbles recorded yet.'}</p>
                        {filtered && (
                            <button
                                type="button"
                                onClick={() => {
                                    setQuery('');
                                    visit({ q: '', period: null });
                                }}
                                className="mt-4 cursor-pointer border border-rule bg-paper px-4 py-2 text-xs font-medium text-ink transition-colors hover:bg-brand hover:text-white"
                            >
                                Reset filters
                            </button>
                        )}
                    </div>
                ) : (
                    <div className="grow border-b border-rule/15">
                        <ListenList
                            listens={listens}
                            username={username}
                            timestamps={period?.day ? 'time' : period ? 'full' : 'relative'}
                            action={(listen) => (
                                <button
                                    type="button"
                                    onClick={() => removeListen(listen.id)}
                                    className="cursor-pointer border border-transparent px-2 py-2.5 font-mono text-xs text-ink-muted transition-colors hover:border-red-600 hover:bg-red-600 hover:text-white focus-visible:outline-2 focus-visible:outline-accent sm:py-0.5"
                                    aria-label={`Delete scrobble of ${listen.track_name}`}
                                >
                                    Delete
                                </button>
                            )}
                        />
                    </div>
                )}

                <div className="mt-auto flex flex-wrap items-center justify-between gap-3 px-5 py-4 text-xs text-ink sm:px-6">
                    <span className="font-mono text-ink-muted tabular-nums">
                        {total > 0
                            ? `Showing ${startIndex}–${endIndex} of ${total.toLocaleString()} · Page ${page}/${totalPages}`
                            : '0 results'}
                    </span>
                    {totalPages > 1 && (
                        <div className="inline-flex items-stretch divide-x divide-rule border border-rule">
                            <button
                                type="button"
                                disabled={page <= 1}
                                onClick={() => visit({ page: page - 1 }, true)}
                                className="min-h-11 cursor-pointer bg-paper px-4 py-1.5 text-ink transition-colors hover:bg-brand hover:text-white disabled:cursor-not-allowed disabled:opacity-35 disabled:hover:bg-paper disabled:hover:text-ink sm:min-h-0 sm:px-3.5"
                            >
                                ← Previous
                            </button>
                            <button
                                type="button"
                                disabled={!has_more}
                                onClick={() => visit({ page: page + 1 }, true)}
                                className="min-h-11 cursor-pointer bg-paper px-4 py-1.5 text-ink transition-colors hover:bg-brand hover:text-white disabled:cursor-not-allowed disabled:opacity-35 disabled:hover:bg-paper disabled:hover:text-ink sm:min-h-0 sm:px-3.5"
                            >
                                Next →
                            </button>
                        </div>
                    )}
                </div>
            </SectionBand>
        </AppLayout>
    );
}
