import { Head, Link, usePage } from '@inertiajs/react';
import DitheredImage from '../components/DitheredImage';
import ListeningReport from '../components/ListeningReport';
import { LINK_WASH } from '../components/MusicLinks';
import SectionBand from '../components/SectionBand';
import AppLayout from '../layouts/AppLayout';
import type { ListenItem, ListeningStats, NowPlayingItem, SharedUser } from '../types/rewind';

interface PublicProfile {
    username: string;
    name: string;
    avatar_url: string | null;
    total_listens: number;
    scrobbling_since: string | null;
}

interface Props {
    profile: PublicProfile;
    now_playing: NowPlayingItem | null;
    stats: ListeningStats;
    recent: ListenItem[];
    range: string;
}

function formatSince(iso: string | null): string {
    if (!iso) {
        return '—';
    }

    return new Date(iso).toLocaleDateString('en-US', { day: 'numeric', month: 'short', year: 'numeric' });
}

export default function Profile({ profile, now_playing, stats, recent, range }: Props) {
    const viewer = usePage<{ auth?: { user: SharedUser | null } }>().props.auth?.user ?? null;
    const isOwner = viewer?.username === profile.username;

    return (
        <AppLayout>
            <Head title={`${profile.name} (@${profile.username}) — Rewind`}>
                <meta
                    name="description"
                    content={`${profile.name}'s listening history on Rewind: ${profile.total_listens.toLocaleString('en-US')} scrobbles.`}
                />
            </Head>

            <SectionBand label="Profile">
                <div className="grid grow grid-cols-2 sm:grid-cols-4 sm:divide-x sm:divide-rule">
                    <div className="col-span-2 flex items-center gap-4 border-b border-rule p-5 sm:gap-5 sm:border-b-0 sm:p-6">
                        {profile.avatar_url ? (
                            <DitheredImage
                                src={profile.avatar_url}
                                alt=""
                                pixels={56}
                                className="size-16 shrink-0 border border-rule sm:size-20"
                            />
                        ) : (
                            <div
                                aria-hidden="true"
                                className="flex size-16 shrink-0 items-center justify-center bg-brand text-3xl font-medium text-white uppercase sm:size-20 sm:text-4xl"
                            >
                                {profile.name.trim().charAt(0) || profile.username.charAt(0)}
                            </div>
                        )}
                        <div className="min-w-0">
                            <h1 className="truncate text-2xl font-medium tracking-tight text-ink sm:text-3xl">
                                {profile.name}
                            </h1>
                            <p className="mt-1 truncate font-mono text-xs text-ink-muted">@{profile.username}</p>
                        </div>
                    </div>
                    <div className="flex flex-col justify-between p-5 sm:p-6">
                        <p className="font-mono text-xs text-ink-muted uppercase">Scrobbles · all time</p>
                        <p className="mt-6 text-4xl font-normal tracking-tight text-ink tabular-nums">
                            {profile.total_listens.toLocaleString('en-US')}
                        </p>
                    </div>
                    <div className="flex flex-col justify-between border-l border-rule p-5 sm:border-l-0 sm:p-6">
                        <p className="font-mono text-xs text-ink-muted uppercase">Scrobbling since</p>
                        <p className="mt-6 text-2xl leading-[33px] font-normal tracking-tight text-ink tabular-nums sm:text-3xl sm:leading-9">
                            {formatSince(profile.scrobbling_since)}
                        </p>
                    </div>
                </div>
            </SectionBand>

            <ListeningReport
                path={`/user/${profile.username}`}
                username={profile.username}
                range={range}
                intro={`What @${profile.username} has been listening to.`}
                now_playing={now_playing}
                stats={stats}
                recent={recent}
                recentAction={
                    isOwner ? (
                        <Link href="/history" className={`text-sm font-medium text-ink ${LINK_WASH}`}>
                            → Full history
                        </Link>
                    ) : undefined
                }
            />
        </AppLayout>
    );
}
