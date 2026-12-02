import { Head, router } from '@inertiajs/react';
import { useState } from 'react';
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

    return (
        <AppLayout>
            <Head title="History — Rewind" />

            <div className="space-y-8">
                <div className="flex flex-wrap items-end justify-between gap-6 border-b-2 border-black pb-7">
                    <div>
                        <p className="font-mono text-xs font-bold tracking-widest text-brand uppercase">[ Archive ]</p>
                        <h1 className="mt-2 font-display text-5xl leading-[0.96] font-extrabold tracking-tight text-black sm:text-6xl">
                            History<span className="text-brand">.</span>
                        </h1>
                        <p className="mt-3 font-mono text-xs font-bold text-ink-muted tabular-nums">
                            {total.toLocaleString()} {total === 1 ? 'SCROBBLE' : 'SCROBBLES'} ARCHIVED
                        </p>
                    </div>

                    <form onSubmit={submitSearch} className="flex w-full items-center gap-2 sm:w-auto">
                        <div className="grow sm:w-72">
                            <input
                                type="search"
                                value={query}
                                onChange={(event) => setQuery(event.target.value)}
                                placeholder="Search artist, track, or album..."
                                className="w-full rounded-full border-2 border-black bg-white px-4 py-2 text-sm text-black placeholder-ink-subtle transition-colors focus:border-brand focus:outline-none"
                            />
                        </div>
                        <button
                            type="submit"
                            className="cursor-pointer shrink-0 rounded-full border-2 border-brand bg-brand px-5 py-2 font-mono text-xs font-bold text-white transition-colors hover:border-brand-hover hover:bg-brand-hover"
                        >
                            Search
                        </button>
                        {search && (
                            <button
                                type="button"
                                onClick={clearSearch}
                                className="cursor-pointer shrink-0 rounded-full border-2 border-black bg-white px-4 py-2 font-mono text-xs font-bold text-black transition-colors hover:bg-black hover:text-white"
                            >
                                Clear
                            </button>
                        )}
                    </form>
                </div>

                <section className="overflow-hidden rounded-2xl border-2 border-black bg-white">
                    {listens.length === 0 ? (
                        <div className="p-12 text-center text-sm font-medium text-ink-muted">
                            {search ? `No scrobbles matched "${search}".` : 'No scrobbles recorded yet.'}
                        </div>
                    ) : (
                        <ul className="divide-y divide-black/15">
                            {listens.map((listen) => (
                                <li
                                    key={listen.id}
                                    className="group flex items-center justify-between gap-4 px-5 py-3.5 transition-colors hover:bg-brand-tint"
                                >
                                    <div className="flex min-w-0 items-center gap-3.5">
                                        <TrackArtwork
                                            src={listen.artwork_url}
                                            alt={listen.release_name ?? listen.track_name}
                                        />
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-bold text-black group-hover:text-brand">
                                                {listen.track_name}
                                            </p>
                                            <p className="truncate text-xs text-ink-muted">
                                                {listen.artist_name}
                                                {listen.release_name ? ` · ${listen.release_name}` : ''}
                                            </p>
                                        </div>
                                    </div>

                                    <div className="flex shrink-0 items-center gap-3 text-xs text-ink-muted">
                                        <span className="hidden rounded-full border border-black/25 bg-white px-2.5 py-0.5 font-mono text-xs text-black sm:inline">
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
                                            className="cursor-pointer rounded-full px-2.5 py-1 font-mono text-xs font-bold text-ink-muted transition-colors hover:bg-red-50 hover:text-red-600"
                                            title="Delete scrobble"
                                        >
                                            Delete
                                        </button>
                                    </div>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>

                {totalPages > 1 && (
                    <div className="flex items-center justify-between font-mono text-xs text-black">
                        <span className="tabular-nums">
                            Page {page} / {totalPages}
                        </span>
                        <div className="flex items-center gap-2">
                            <button
                                type="button"
                                disabled={page <= 1}
                                onClick={() => goToPage(page - 1)}
                                className="cursor-pointer rounded-full border-2 border-black bg-white px-4 py-1.5 font-bold text-black transition-colors hover:bg-black hover:text-white disabled:cursor-not-allowed disabled:opacity-35"
                            >
                                ← Prev
                            </button>
                            <button
                                type="button"
                                disabled={!has_more}
                                onClick={() => goToPage(page + 1)}
                                className="cursor-pointer rounded-full border-2 border-black bg-white px-4 py-1.5 font-bold text-black transition-colors hover:bg-black hover:text-white disabled:cursor-not-allowed disabled:opacity-35"
                            >
                                Next →
                            </button>
                        </div>
                    </div>
                )}
            </div>
        </AppLayout>
    );
}
