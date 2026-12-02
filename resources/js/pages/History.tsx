import { Head, router } from '@inertiajs/react';
import { useState } from 'react';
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

            <div className="space-y-6">
                <div className="flex flex-wrap items-end justify-between gap-4">
                    <div>
                        <h1 className="font-serif text-3xl tracking-tight text-white">Listening History</h1>
                        <p className="mt-1 text-sm text-zinc-400">
                            {total.toLocaleString()} {total === 1 ? 'scrobble' : 'scrobbles'} archived
                        </p>
                    </div>

                    <form onSubmit={submitSearch} className="flex items-center gap-2">
                        <input
                            type="search"
                            value={query}
                            onChange={(event) => setQuery(event.target.value)}
                            placeholder="Search artist, track, or album..."
                            className="w-64 rounded-xl border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-sm text-white placeholder-zinc-500 focus:border-amber-400 focus:outline-none"
                        />
                        <button
                            type="submit"
                            className="cursor-pointer rounded-xl bg-zinc-800 px-4 py-2 text-sm font-medium text-zinc-100 transition-colors hover:bg-zinc-700"
                        >
                            Search
                        </button>
                    </form>
                </div>

                <section className="overflow-hidden rounded-2xl border border-zinc-800/80 bg-zinc-900/60">
                    {listens.length === 0 ? (
                        <div className="p-10 text-center text-sm text-zinc-500">
                            {search ? `No scrobbles matched "${search}".` : 'No scrobbles recorded yet.'}
                        </div>
                    ) : (
                        <ul className="divide-y divide-zinc-800/70">
                            {listens.map((listen) => (
                                <li
                                    key={listen.id}
                                    className="flex items-center justify-between gap-4 px-5 py-3.5 transition-colors hover:bg-zinc-800/30"
                                >
                                    <div className="flex min-w-0 items-center gap-3.5">
                                        {listen.artwork_url ? (
                                            <img
                                                src={listen.artwork_url}
                                                alt={listen.release_name ?? listen.track_name}
                                                className="size-10 shrink-0 rounded-lg object-cover"
                                            />
                                        ) : (
                                            <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-zinc-800 text-xs text-zinc-500">
                                                ♪
                                            </div>
                                        )}
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-medium text-zinc-100">
                                                {listen.track_name}
                                            </p>
                                            <p className="truncate text-xs text-zinc-400">
                                                {listen.artist_name}
                                                {listen.release_name ? ` · ${listen.release_name}` : ''}
                                            </p>
                                        </div>
                                    </div>

                                    <div className="flex shrink-0 items-center gap-3 text-xs text-zinc-500">
                                        <span className="hidden rounded bg-zinc-800 px-2 py-0.5 text-[11px] text-zinc-400 sm:inline">
                                            {listen.source}
                                        </span>
                                        <span className="hidden font-mono md:inline">
                                            {formatDurationMs(listen.duration_ms)}
                                        </span>
                                        <time dateTime={listen.played_at} title={listen.played_at}>
                                            {formatRelativeTime(listen.played_at)}
                                        </time>
                                        <button
                                            type="button"
                                            onClick={() => removeListen(listen.id)}
                                            className="cursor-pointer rounded-lg px-2 py-1 text-zinc-500 transition-colors hover:bg-rose-500/10 hover:text-rose-400"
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
                    <div className="flex items-center justify-between text-xs text-zinc-400">
                        <span>
                            Page {page} of {totalPages}
                        </span>
                        <div className="flex items-center gap-2">
                            <button
                                type="button"
                                disabled={page <= 1}
                                onClick={() => goToPage(page - 1)}
                                className="cursor-pointer rounded-lg border border-zinc-800 px-3 py-1.5 text-zinc-200 transition-colors hover:bg-zinc-900 disabled:cursor-not-allowed disabled:opacity-40"
                            >
                                Previous
                            </button>
                            <button
                                type="button"
                                disabled={!has_more}
                                onClick={() => goToPage(page + 1)}
                                className="cursor-pointer rounded-lg border border-zinc-800 px-3 py-1.5 text-zinc-200 transition-colors hover:bg-zinc-900 disabled:cursor-not-allowed disabled:opacity-40"
                            >
                                Next
                            </button>
                        </div>
                    </div>
                )}
            </div>
        </AppLayout>
    );
}
