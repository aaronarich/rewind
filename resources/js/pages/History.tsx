import { Head, router } from '@inertiajs/react';
import { useState } from 'react';
import SectionBand from '../components/SectionBand';
import TrackArtwork from '../components/TrackArtwork';
import AppLayout from '../layouts/AppLayout';
import type { ListenItem } from '../types/rewind';
import { formatDurationMs, formatRelativeTime } from '../types/rewind';

interface Props {
    listens: ListenItem[];
    search: string;
    page: number;
    per_page: number;
    total: number;
    has_more: boolean;
}

export default function History({ listens, search, page, per_page, total, has_more }: Props) {
    const [query, setQuery] = useState(search);

    function submitSearch(event: React.FormEvent) {
        event.preventDefault();
        router.get('/history', { q: query || undefined, page: 1 }, { preserveState: true });
    }

    function clearSearch() {
        setQuery('');
        router.get('/history', { page: 1 }, { preserveState: true });
    }

    function goToPage(nextPage: number) {
        router.get('/history', { q: search || undefined, page: nextPage }, { preserveScroll: true });
    }

    function removeListen(id: number) {
        router.delete(`/listens/${id}`, { preserveScroll: true });
    }

    const totalPages = Math.max(1, Math.ceil(total / per_page));
    const startIndex = total === 0 ? 0 : (page - 1) * per_page + 1;
    const endIndex = Math.min(total, page * per_page);

    return (
        <AppLayout>
            <Head title="History — Rewind" />

            {/* Sub-header strip with integrated flush search */}
            <div className="flex flex-wrap items-stretch justify-between border-b border-black bg-white">
                <div className="flex items-center px-4 py-3 text-sm text-black sm:px-5">
                    Listening history —{' '}
                    <span className="ml-1.5 font-mono text-xs text-brand tabular-nums">
                        {total.toLocaleString()} {total === 1 ? 'scrobble' : 'scrobbles'}
                        {search ? ` matching "${search}"` : ''}
                    </span>
                </div>

                <form
                    onSubmit={submitSearch}
                    className="flex w-full items-stretch border-t border-black sm:w-auto sm:border-t-0 sm:border-l"
                >
                    <input
                        type="search"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Search artist, track, or album..."
                        className="min-w-0 grow bg-white px-4 py-2.5 text-sm text-black placeholder-ink-subtle focus:bg-brand-tint focus:outline-none sm:w-72"
                    />
                    <button
                        type="submit"
                        className="cursor-pointer shrink-0 border-l border-black bg-brand px-5 py-2.5 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                    >
                        Search
                    </button>
                    {search && (
                        <button
                            type="button"
                            onClick={clearSearch}
                            className="cursor-pointer shrink-0 border-l border-black bg-white px-4 py-2.5 text-sm text-black transition-colors hover:bg-black hover:text-white"
                        >
                            Clear
                        </button>
                    )}
                </form>
            </div>

            <SectionBand label="Archive" last>
                {listens.length === 0 ? (
                    <div className="flex grow flex-col items-center justify-center p-12 text-center text-sm text-ink-muted">
                        <p>{search ? `No scrobbles matched "${search}".` : 'No scrobbles recorded yet.'}</p>
                        {search && (
                            <button
                                type="button"
                                onClick={clearSearch}
                                className="mt-4 cursor-pointer border border-black bg-white px-4 py-2 text-xs font-medium text-black transition-colors hover:bg-brand hover:text-white"
                            >
                                Reset search
                            </button>
                        )}
                    </div>
                ) : (
                    <div className="grow">
                        <ul className="divide-y divide-black/15 border-b border-black/15">
                            {listens.map((listen) => (
                                <li
                                    key={listen.id}
                                    className="group flex items-center justify-between gap-4 px-5 py-3.5 transition-colors hover:bg-brand-tint sm:px-6"
                                >
                                    <div className="flex min-w-0 items-center gap-3.5">
                                        <TrackArtwork
                                            src={listen.artwork_url}
                                            alt={listen.release_name ?? listen.track_name}
                                        />
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-medium text-black group-hover:text-brand">
                                                {listen.track_name}
                                            </p>
                                            <p className="truncate text-xs text-ink-muted">
                                                {listen.artist_name}
                                                {listen.release_name ? ` — ${listen.release_name}` : ''}
                                            </p>
                                        </div>
                                    </div>

                                    <div className="flex shrink-0 items-center gap-4 text-xs text-ink-muted">
                                        <span className="hidden border border-black bg-white px-2 py-0.5 font-mono text-xs text-black sm:inline">
                                            {listen.source}
                                        </span>
                                        <span className="hidden font-mono tabular-nums md:inline">
                                            {formatDurationMs(listen.duration_ms)}
                                        </span>
                                        <time
                                            dateTime={listen.played_at}
                                            title={listen.played_at}
                                            className="w-16 text-right font-mono tabular-nums"
                                        >
                                            {formatRelativeTime(listen.played_at)}
                                        </time>
                                        <button
                                            type="button"
                                            onClick={() => removeListen(listen.id)}
                                            className="cursor-pointer border border-transparent px-2 py-0.5 font-mono text-xs text-ink-muted transition-colors hover:border-red-600 hover:bg-red-600 hover:text-white"
                                            title="Delete scrobble"
                                        >
                                            Delete
                                        </button>
                                    </div>
                                </li>
                            ))}
                        </ul>
                    </div>
                )}

                <div className="mt-auto flex items-stretch justify-between border-t border-black bg-white text-xs text-black">
                    <span className="flex items-center px-5 py-3 font-mono text-ink-muted tabular-nums sm:px-6">
                        {total > 0
                            ? `Showing ${startIndex}–${endIndex} of ${total.toLocaleString()} · Page ${page}/${totalPages}`
                            : '0 results'}
                    </span>
                    {totalPages > 1 && (
                        <div className="flex items-stretch divide-x divide-black border-l border-black">
                            <button
                                type="button"
                                disabled={page <= 1}
                                onClick={() => goToPage(page - 1)}
                                className="cursor-pointer bg-white px-4 py-3 text-black transition-colors hover:bg-brand hover:text-white disabled:cursor-not-allowed disabled:opacity-35 disabled:hover:bg-white disabled:hover:text-black"
                            >
                                ← Previous
                            </button>
                            <button
                                type="button"
                                disabled={!has_more}
                                onClick={() => goToPage(page + 1)}
                                className="cursor-pointer bg-white px-4 py-3 text-black transition-colors hover:bg-brand hover:text-white disabled:cursor-not-allowed disabled:opacity-35 disabled:hover:bg-white disabled:hover:text-black"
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
