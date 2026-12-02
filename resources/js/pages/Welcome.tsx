import { Head, Link } from '@inertiajs/react';
import BrandMark from '../components/BrandMark';
import SectionBand from '../components/SectionBand';

interface Props {
    allow_registration: boolean;
}

export default function Welcome({ allow_registration }: Props) {
    return (
        <>
            <Head title="Rewind — Own Your Listening History" />
            <div className="flex min-h-screen flex-col bg-white text-black">
                <header className="border-b border-black bg-white">
                    <div className="flex min-h-12 w-full items-stretch justify-between">
                        <div className="flex min-w-0 items-stretch divide-x divide-black">
                            <div className="flex shrink-0 items-center gap-2.5 px-4 text-sm font-medium text-black sm:px-5">
                                <BrandMark size="sm" />
                                <span className="underline decoration-1 underline-offset-4">Rewind</span>
                            </div>
                            <div className="hidden items-center px-5 text-sm text-black sm:flex">
                                A self-hosted music scrobbler &amp; listening history API.
                            </div>
                        </div>

                        <div className="flex shrink-0 items-stretch divide-x divide-black border-l border-black">
                            <Link
                                href="/login"
                                className="flex items-center bg-brand px-5 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                            >
                                → Sign in
                            </Link>
                        </div>
                    </div>
                </header>

                <div className="border-b border-black bg-white px-4 py-3 text-sm text-black sm:px-5">
                    Own every play from Spotify and ListenBrainz-compatible scrobblers in your own SQLite database.
                </div>

                <main className="flex w-full grow flex-col">
                    <SectionBand label="Get started" fill>
                        <div className="grid grow divide-y divide-black lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                            <div className="flex flex-col justify-center p-6 sm:p-10 lg:col-span-8">
                                <h1 className="max-w-xl text-4xl leading-tight font-medium tracking-tight text-black sm:text-6xl">
                                    Own your listening history.
                                </h1>
                                <p className="mt-5 max-w-xl text-base leading-relaxed text-ink-muted">
                                    Archive your plays locally on a Raspberry Pi, inspect your listening stats, and
                                    serve a fast, CORS-ready JSON API for your personal website.
                                </p>

                                <div className="mt-8 flex flex-wrap items-stretch gap-3">
                                    <Link
                                        href="/login"
                                        className="border border-black bg-brand px-6 py-3 text-sm font-medium text-white transition-colors hover:bg-brand-hover"
                                    >
                                        → Sign in to Rewind
                                    </Link>
                                    {allow_registration && (
                                        <Link
                                            href="/register"
                                            className="border border-black bg-white px-6 py-3 text-sm font-medium text-black transition-colors hover:bg-black hover:text-white"
                                        >
                                            Create account
                                        </Link>
                                    )}
                                </div>
                            </div>

                            <div className="flex flex-col bg-white lg:col-span-4">
                                <div className="flex items-center justify-between border-b border-black bg-brand px-4 py-2 font-mono text-xs text-white uppercase">
                                    <span>Public API preview</span>
                                    <span>200 OK</span>
                                </div>
                                <pre className="grow overflow-x-auto p-5 font-mono text-xs leading-relaxed text-black">
                                    {`GET /api/users/aaron/now-playing

{
  "playing": true,
  "track": {
    "artist": "Radiohead",
    "track": "Weird Fishes/Arpeggi",
    "album": "In Rainbows",
    "source": "spotify"
  }
}`}
                                </pre>
                                <div className="border-t border-black px-4 py-2 font-mono text-xs text-ink-muted">
                                    CORS-enabled · 30s cache header
                                </div>
                            </div>
                        </div>
                    </SectionBand>

                    <SectionBand label="Features" last fill={false}>
                        <div className="grid grow divide-y divide-black sm:grid-cols-3 sm:divide-x sm:divide-y-0">
                            <div className="p-6">
                                <p className="font-mono text-xs text-brand">01</p>
                                <h2 className="mt-2 text-base font-medium text-black">ListenBrainz API</h2>
                                <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                                    Point Web Scrobbler, Pano Scrobbler, or Navidrome straight at your Raspberry Pi.
                                </p>
                            </div>
                            <div className="p-6">
                                <p className="font-mono text-xs text-brand">02</p>
                                <h2 className="mt-2 text-base font-medium text-black">Spotify Sync</h2>
                                <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                                    Scheduled background polling keeps your recently played tracks archived
                                    automatically.
                                </p>
                            </div>
                            <div className="p-6">
                                <p className="font-mono text-xs text-brand">03</p>
                                <h2 className="mt-2 text-base font-medium text-black">Website JSON API</h2>
                                <p className="mt-2 text-sm leading-relaxed text-ink-muted">
                                    Clean endpoints for now playing, recent plays, and listening stats.
                                </p>
                            </div>
                        </div>
                    </SectionBand>
                </main>

                <footer className="mt-auto flex flex-wrap items-stretch justify-between border-t border-black bg-white text-xs text-black">
                    <div className="flex items-center px-4 py-3 font-mono text-ink-muted sm:px-5">
                        Self-hosted · SQLite + ListenBrainz API
                    </div>
                    <div className="flex items-stretch divide-x divide-black border-t border-black sm:border-t-0 sm:border-l">
                        <Link
                            href="/login"
                            className="flex items-center px-4 py-3 transition-colors hover:bg-brand-tint hover:text-brand"
                        >
                            → <span className="ml-1.5 underline decoration-1 underline-offset-4">Sign in</span>
                        </Link>
                        <div className="flex items-center px-4 py-3 font-mono">Rewind</div>
                    </div>
                </footer>
            </div>
        </>
    );
}
