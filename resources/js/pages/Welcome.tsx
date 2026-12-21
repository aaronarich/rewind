import { Head, Link } from '@inertiajs/react';
import { BUTTON_PRIMARY, BUTTON_SECONDARY } from '../components/Controls';
import { PREFETCH } from '../components/MusicLinks';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';

interface SampleTrack {
    username: string;
    artist: string;
    track: string;
    album: string | null;
    source: string;
}

interface RecentTrack {
    artist: string;
    track: string;
}

interface Props {
    allow_registration: boolean;
    /** A random scrobble from a public profile, or null on an install with none yet. */
    sample_track: SampleTrack | null;
    /** The latest scrobbles from the same profile. */
    recent_tracks: RecentTrack[];
}

const PLACEHOLDER_TRACK: SampleTrack = {
    username: 'aaron',
    artist: 'Radiohead',
    track: 'Weird Fishes/Arpeggi',
    album: 'In Rainbows',
    source: 'spotify',
};

const PLACEHOLDER_RECENT: RecentTrack[] = [
    { artist: 'Radiohead', track: 'Nude' },
    { artist: 'Radiohead', track: 'Bodysnatchers' },
    { artist: 'Radiohead', track: '15 Step' },
];

export default function Welcome({ allow_registration, sample_track, recent_tracks }: Props) {
    const sample = sample_track ?? PLACEHOLDER_TRACK;
    const recent = recent_tracks.length > 0 ? recent_tracks : PLACEHOLDER_RECENT;

    const nowPlaying = JSON.stringify(
        {
            playing: true,
            track: { artist: sample.artist, track: sample.track, album: sample.album, source: sample.source },
        },
        null,
        2,
    );
    // One listen per line keeps five of them inside the panel.
    const listens = recent
        .map((listen) => `    { "artist": ${JSON.stringify(listen.artist)}, "track": ${JSON.stringify(listen.track)} }`)
        .join(',\n');
    const preview = [
        `GET /api/users/${sample.username}/now-playing`,
        nowPlaying,
        `GET /api/users/${sample.username}/recent?limit=${recent.length}`,
        `{\n  "listens": [\n${listens}\n  ]\n}`,
    ].join('\n\n');

    return (
        <>
            <Head title="Rewind — Own Your Listening History" />
            <div className="border-b border-rule bg-paper px-4 py-3 text-sm text-ink sm:px-5">
                Own every play from Spotify and ListenBrainz-compatible scrobblers in your own SQLite database.
            </div>

            <SectionBand label="Get started" fill>
                <div className="grid grow divide-y divide-rule lg:grid-cols-12 lg:divide-x lg:divide-y-0">
                    <div className="flex min-w-0 flex-col justify-center p-6 sm:p-10 lg:col-span-8">
                        <h1 className="max-w-xl text-4xl leading-tight font-medium tracking-tight text-ink sm:text-6xl">
                            Own your listening history.
                        </h1>
                        <p className="mt-5 max-w-xl text-base leading-relaxed text-ink-muted">
                            Archive your plays locally on a Raspberry Pi, inspect your listening stats, and serve a
                            fast, CORS-ready JSON API for your personal website.
                        </p>

                        <div className="mt-8 flex flex-wrap items-stretch gap-3">
                            <Link
                                href="/login"
                                {...PREFETCH}
                                className={`border border-rule ${BUTTON_PRIMARY} px-6! py-3!`}
                            >
                                → Sign in to Rewind
                            </Link>
                            {allow_registration && (
                                <Link href="/register" className={`border border-rule ${BUTTON_SECONDARY} px-6! py-3!`}>
                                    Create account
                                </Link>
                            )}
                        </div>
                    </div>

                    <div className="flex min-w-0 flex-col bg-paper lg:col-span-4">
                        <div className="flex items-center justify-between border-b border-rule bg-brand px-4 py-2 font-mono text-xs text-white uppercase">
                            <span>Public API preview</span>
                            <span>200 OK</span>
                        </div>
                        <pre className="grow overflow-x-auto p-5 font-mono text-xs leading-5 text-ink">{preview}</pre>
                        <div className="border-t border-rule px-4 py-2 font-mono text-xs text-ink-muted">
                            CORS-enabled · 30s cache header
                        </div>
                    </div>
                </div>
            </SectionBand>

            <SectionBand label="Features" last fill={false}>
                <div className="grid grow grid-cols-1 divide-y divide-rule sm:grid-cols-3 sm:divide-x sm:divide-y-0">
                    <div className="p-6">
                        <p className="font-mono text-xs text-accent">01</p>
                        <h2 className="mt-2 text-base font-medium text-ink">ListenBrainz API</h2>
                        <p className="mt-2 text-sm leading-6 text-ink-muted">
                            Point Web Scrobbler, Pano Scrobbler, or Navidrome straight at your Raspberry Pi.
                        </p>
                    </div>
                    <div className="p-6">
                        <p className="font-mono text-xs text-accent">02</p>
                        <h2 className="mt-2 text-base font-medium text-ink">Spotify Sync</h2>
                        <p className="mt-2 text-sm leading-6 text-ink-muted">
                            Scheduled background polling keeps your recently played tracks archived automatically.
                        </p>
                    </div>
                    <div className="p-6">
                        <p className="font-mono text-xs text-accent">03</p>
                        <h2 className="mt-2 text-base font-medium text-ink">Website JSON API</h2>
                        <p className="mt-2 text-sm leading-6 text-ink-muted">
                            Clean endpoints for now playing, recent plays, and listening stats.
                        </p>
                    </div>
                </div>
            </SectionBand>
        </>
    );
}

Welcome.layout = AppLayout;
