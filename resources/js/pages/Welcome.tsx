import { Head, Link } from '@inertiajs/react';
import BrandMark from '../components/BrandMark';

interface Props {
    allow_registration: boolean;
}

export default function Welcome({ allow_registration }: Props) {
    return (
        <>
            <Head title="Rewind — Own Your Listening History" />
            <div className="flex min-h-screen flex-col bg-white text-black">
                <header className="border-b-2 border-black">
                    <div className="mx-auto flex h-16 max-w-5xl items-center justify-between px-4 sm:px-6">
                        <div className="group flex items-center gap-2.5 text-lg font-extrabold tracking-tight text-black">
                            <BrandMark size="md" />
                            <span>Rewind</span>
                        </div>
                        <Link
                            href="/login"
                            className="rounded-full border-2 border-black bg-brand px-4 py-1.5 font-mono text-xs font-bold text-white transition-transform hover:-translate-y-0.5 hover:bg-brand-hover"
                        >
                            Sign in →
                        </Link>
                    </div>
                </header>

                <main className="mx-auto flex w-full max-w-5xl grow flex-col justify-center px-4 py-16 sm:px-6 sm:py-24">
                    <div className="max-w-3xl">
                        <p className="font-mono text-xs font-bold tracking-widest text-brand uppercase">
                            [ Self-Hosted Scrobbler &amp; Listening API ]
                        </p>
                        <h1 className="mt-4 font-display text-6xl leading-[0.95] font-extrabold tracking-tight text-black sm:text-7xl">
                            Own your listening history<span className="text-brand">.</span>
                        </h1>
                        <p className="mt-6 max-w-xl text-base leading-relaxed font-medium text-ink-muted sm:text-lg">
                            Rewind archives every play from Spotify and ListenBrainz-compatible scrobblers into your own
                            SQLite database, and serves a fast, clean JSON API for your personal website.
                        </p>

                        <div className="mt-9 flex flex-wrap items-center gap-3">
                            <Link
                                href="/login"
                                className="shadow-ink-hard rounded-full border-2 border-black bg-brand px-7 py-3 font-mono text-xs font-bold text-white transition-transform hover:-translate-y-0.5 hover:bg-brand-hover"
                            >
                                Sign in to Rewind →
                            </Link>
                            {allow_registration && (
                                <Link
                                    href="/register"
                                    className="rounded-full border-2 border-black bg-white px-7 py-3 font-mono text-xs font-bold text-black transition-colors hover:bg-black hover:text-white"
                                >
                                    Create account
                                </Link>
                            )}
                        </div>
                    </div>

                    <div className="mt-20 grid gap-8 border-t-2 border-black pt-10 sm:grid-cols-3">
                        <div>
                            <p className="font-mono text-xs font-bold text-brand">[01]</p>
                            <h2 className="mt-2 font-display text-xl font-extrabold text-black">ListenBrainz API</h2>
                            <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                                Point Web Scrobbler, Pano Scrobbler, or Navidrome straight at your Raspberry Pi.
                            </p>
                        </div>
                        <div>
                            <p className="font-mono text-xs font-bold text-brand">[02]</p>
                            <h2 className="mt-2 font-display text-xl font-extrabold text-black">Spotify Sync</h2>
                            <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                                Scheduled background polling keeps your recently played tracks archived automatically.
                            </p>
                        </div>
                        <div>
                            <p className="font-mono text-xs font-bold text-brand">[03]</p>
                            <h2 className="mt-2 font-display text-xl font-extrabold text-black">Website JSON API</h2>
                            <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                                CORS-ready endpoints for now playing, recent plays, and listening stats.
                            </p>
                        </div>
                    </div>
                </main>
            </div>
        </>
    );
}
