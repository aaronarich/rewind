import { Head, Link } from '@inertiajs/react';

interface Props {
    allow_registration: boolean;
}

export default function Welcome({ allow_registration }: Props) {
    return (
        <>
            <Head title="Rewind — Own Your Listening History" />
            <div className="flex min-h-screen flex-col items-center justify-center bg-zinc-950 px-6 py-16 text-zinc-100">
                <div className="w-full max-w-2xl text-center">
                    <div className="mx-auto mb-6 flex size-14 items-center justify-center rounded-2xl bg-gradient-to-br from-amber-400 to-rose-500 text-lg font-bold text-zinc-950 shadow-lg shadow-amber-500/20">
                        RW
                    </div>

                    <p className="mb-3 text-xs font-semibold tracking-widest text-amber-400 uppercase">
                        Self-Hosted Scrobbler &amp; Listening API
                    </p>
                    <h1 className="font-serif text-5xl tracking-tight text-white sm:text-6xl">
                        Own your listening history.
                    </h1>
                    <p className="mx-auto mt-5 max-w-xl text-base leading-relaxed text-zinc-400">
                        Rewind captures your plays from Spotify and ListenBrainz-compatible scrobblers into your own
                        SQLite database—and serves a fast, clean JSON API for your personal website.
                    </p>

                    <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
                        <Link
                            href="/login"
                            className="rounded-xl bg-amber-500 px-6 py-3 text-sm font-semibold text-zinc-950 transition-colors hover:bg-amber-400"
                        >
                            Sign in
                        </Link>
                        {allow_registration && (
                            <Link
                                href="/register"
                                className="rounded-xl border border-zinc-800 bg-zinc-900 px-6 py-3 text-sm font-semibold text-zinc-100 transition-colors hover:border-zinc-700 hover:bg-zinc-800"
                            >
                                Create account
                            </Link>
                        )}
                    </div>

                    <div className="mt-14 grid gap-4 text-left sm:grid-cols-3">
                        <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/50 p-5">
                            <p className="text-sm font-semibold text-white">ListenBrainz API</p>
                            <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                                Point Web Scrobbler, Pano Scrobbler, or Navidrome straight at your Raspberry Pi.
                            </p>
                        </div>
                        <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/50 p-5">
                            <p className="text-sm font-semibold text-white">Spotify Sync</p>
                            <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                                Scheduled background polling keeps your recently played tracks archived automatically.
                            </p>
                        </div>
                        <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/50 p-5">
                            <p className="text-sm font-semibold text-white">Website JSON API</p>
                            <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                                CORS-ready endpoints for now playing, recent plays, and listening stats.
                            </p>
                        </div>
                    </div>
                </div>
            </div>
        </>
    );
}
