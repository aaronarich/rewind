import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import BrandMark from '../components/BrandMark';
import { NavigationProgress } from '../components/Dither';
import { PREFETCH } from '../components/MusicLinks';
import ThemeToggle from '../components/ThemeToggle';
import { WhimsyLayer, WhimsyToggle, useHoldToRewind } from '../components/Whimsy';
import type { SharedUser } from '../types/rewind';

interface PageProps {
    name?: string;
    status?: string | null;
    auth?: {
        user: SharedUser | null;
    };
    [key: string]: unknown;
}

// Where the header says what the page is for instead of offering the way to it.
const AUTH_PAGES: Record<string, string> = { '/login': 'Authentication', '/register': 'Registration' };

/**
 * The header and footer around every page. Pages name it as their persistent layout (`Page.layout = AppLayout`),
 * so moving between pages swaps only what is between them: the header keeps its place, its focus and its state.
 */
export default function AppLayout({ children }: { children: ReactNode }) {
    const page = usePage<PageProps>();
    const user = page.props.auth?.user ?? null;
    const status = page.props.status ?? null;
    const toast = page.flash?.toast;
    const currentPath = page.url.split('?')[0];
    const authPage = AUTH_PAGES[currentPath];
    const holdToRewind = useHoldToRewind();

    const navItems = [
        { href: '/dashboard', label: 'Dashboard' },
        { href: '/history', label: 'History' },
        { href: '/settings', label: 'Settings' },
    ];

    return (
        <div className="flex min-h-screen flex-col bg-paper text-ink">
            <header className="sticky top-0 z-20 border-b border-rule bg-paper">
                <div className="flex w-full flex-wrap items-stretch">
                    <Link
                        href={user ? '/dashboard' : '/'}
                        {...PREFETCH}
                        {...holdToRewind}
                        className="flex touch-manipulation select-none [-webkit-touch-callout:none] min-h-12 shrink-0 items-center gap-2.5 border-r border-rule px-5 text-sm font-medium text-ink transition-colors hover:bg-brand-tint hover:text-accent focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:px-5"
                    >
                        <BrandMark size="sm" />
                        <span>Rewind</span>
                    </Link>

                    {user ? (
                        // Three tabs don't fit beside the brand and Sign out on a phone, so there they take a row of
                        // their own, each a third of the width.
                        <nav
                            aria-label="Primary"
                            className="order-last grid w-full grid-cols-3 divide-x divide-rule border-t border-rule sm:order-none sm:flex sm:w-auto sm:items-stretch sm:border-t-0 sm:border-r"
                        >
                            {navItems.map((item) => {
                                const active = currentPath === item.href;
                                return (
                                    <Link
                                        key={item.href}
                                        href={item.href}
                                        {...PREFETCH}
                                        aria-current={active ? 'page' : undefined}
                                        className={`flex min-h-11 items-center justify-center px-4 text-sm whitespace-nowrap transition-colors focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:min-h-0 sm:px-5 ${
                                            active
                                                ? 'bg-brand font-medium text-white'
                                                : 'bg-paper text-ink hover:bg-brand-tint hover:text-accent'
                                        }`}
                                    >
                                        {item.label}
                                    </Link>
                                );
                            })}
                        </nav>
                    ) : (
                        <div className="hidden items-center px-5 text-sm text-ink sm:flex">
                            Self-hosted music scrobbler &amp; listening history API.
                        </div>
                    )}

                    <div
                        className={`ml-auto flex shrink-0 items-stretch divide-x divide-rule border-l border-rule ${user ? '' : 'w-1/4 sm:w-auto'}`}
                    >
                        {user ? (
                            <>
                                {user.public_profile ? (
                                    <Link
                                        href={`/user/${user.username}`}
                                        {...PREFETCH}
                                        title="View your public profile"
                                        className="flex min-w-28 items-center justify-center px-4 font-mono text-xs text-ink transition-colors hover:bg-brand-tint hover:text-accent focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent"
                                    >
                                        @{user.username}
                                    </Link>
                                ) : (
                                    <span className="flex min-w-28 items-center justify-center px-4 font-mono text-xs text-ink">
                                        @{user.username}
                                    </span>
                                )}
                                <Link
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    className="flex cursor-pointer items-center px-4 text-sm text-ink transition-colors hover:bg-brand hover:text-white focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:w-28 sm:justify-center sm:px-0"
                                >
                                    → Sign out
                                </Link>
                            </>
                        ) : authPage ? (
                            <span className="flex grow items-center justify-center px-4 font-mono text-xs text-ink-muted sm:grow-0 sm:px-5">
                                {authPage}
                            </span>
                        ) : (
                            <Link
                                href="/login"
                                {...PREFETCH}
                                className="flex grow items-center justify-center bg-brand px-0 text-sm font-medium text-white transition-colors hover:bg-brand-hover focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-ink sm:w-28 sm:grow-0"
                            >
                                → Sign in
                            </Link>
                        )}
                    </div>
                </div>
                {/* Hangs from the header's lower edge, over the top of the page, the way iOS pins it under the bar. */}
                <NavigationProgress className="absolute inset-x-0 top-full" />
            </header>

            {(typeof toast === 'string' || typeof status === 'string') && (
                <div
                    role="status"
                    className="flex items-center gap-2.5 border-b border-rule bg-brand-tint px-4 py-2.5 text-sm text-ink sm:px-5"
                >
                    <span aria-hidden="true" className="size-2 shrink-0 bg-brand" />
                    <span>{typeof toast === 'string' ? toast : status}</span>
                </div>
            )}

            <main className="flex w-full grow flex-col">{children}</main>

            <footer className="mt-auto flex flex-wrap items-stretch justify-between border-t border-rule bg-paper text-xs text-ink">
                <div className="flex items-center px-4 py-3 font-mono text-ink-muted sm:px-5">
                    Self-hosted · SQLite + ListenBrainz API
                </div>
                <div className="flex w-full items-stretch divide-x divide-rule border-t border-rule max-sm:*:flex-1 max-sm:*:justify-center sm:w-auto sm:border-t-0 sm:border-l">
                    <ThemeToggle className="px-4 py-3 sm:w-28 sm:justify-center sm:px-0" />
                    <WhimsyToggle className="px-4 py-3 sm:w-28 sm:justify-center sm:px-0" />
                    {user && (
                        <Link
                            href="/settings"
                            {...PREFETCH}
                            className="flex items-center px-4 py-3 transition-colors hover:bg-brand-tint hover:text-accent sm:w-28 sm:justify-center sm:px-0"
                        >
                            → API settings
                        </Link>
                    )}
                    {/* The name is in the header too; on a phone the switches need the room more. */}
                    <div className="hidden items-center px-4 py-3 font-mono sm:flex sm:w-28 sm:justify-center sm:px-0">
                        Rewind
                    </div>
                </div>
            </footer>

            <WhimsyLayer />
        </div>
    );
}
