import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import BrandMark from '../components/BrandMark';
import ThemeToggle from '../components/ThemeToggle';
import type { SharedUser } from '../types/rewind';

interface PageProps {
    name?: string;
    status?: string | null;
    auth?: {
        user: SharedUser | null;
    };
    [key: string]: unknown;
}

export default function AppLayout({ children }: { children: ReactNode }) {
    const page = usePage<PageProps>();
    const user = page.props.auth?.user ?? null;
    const status = page.props.status ?? null;
    const toast = page.flash?.toast;
    const currentPath = page.url.split('?')[0];

    const navItems = [
        { href: '/dashboard', label: 'Dashboard' },
        { href: '/history', label: 'History' },
        { href: '/settings', label: 'Settings' },
    ];

    return (
        <div className="flex min-h-screen flex-col bg-paper text-ink">
            <header className="sticky top-0 z-20 border-b border-rule bg-paper">
                <div className="flex min-h-12 w-full items-stretch justify-between">
                    <div className="flex min-w-0 items-stretch divide-x divide-rule">
                        <Link
                            href={user ? '/dashboard' : '/'}
                            className="flex shrink-0 items-center gap-2.5 px-4 text-sm font-medium text-ink transition-colors hover:text-accent focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:px-5"
                        >
                            <BrandMark size="sm" />
                            <span className="underline decoration-1 underline-offset-4">Rewind</span>
                        </Link>

                        {user ? (
                            <nav
                                aria-label="Primary"
                                className="flex items-stretch divide-x divide-rule overflow-x-auto border-r border-rule"
                            >
                                {navItems.map((item) => {
                                    const active = currentPath === item.href;
                                    return (
                                        <Link
                                            key={item.href}
                                            href={item.href}
                                            className={`flex items-center px-4 text-sm whitespace-nowrap transition-colors focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:px-5 ${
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
                    </div>

                    {/* Overlaps the nav's right rule by 1px when the nav scrolls on narrow screens, so the two don't double up. */}
                    <div className="-ml-px flex shrink-0 items-stretch divide-x divide-rule border-l border-rule">
                        {user ? (
                            <>
                                {user.public_profile ? (
                                    <Link
                                        href={`/user/${user.username}`}
                                        title="View your public profile"
                                        className="hidden min-w-28 items-center justify-center px-4 font-mono text-xs text-ink transition-colors hover:bg-brand-tint hover:text-accent focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent sm:flex"
                                    >
                                        @{user.username}
                                    </Link>
                                ) : (
                                    <span className="hidden min-w-28 items-center justify-center px-4 font-mono text-xs text-ink sm:flex">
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
                        ) : (
                            <Link
                                href="/login"
                                className="flex items-center bg-brand px-5 text-sm font-medium text-white transition-colors hover:bg-brand-hover focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-ink sm:w-28 sm:justify-center sm:px-0"
                            >
                                → Sign in
                            </Link>
                        )}
                    </div>
                </div>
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
                <div className="flex items-stretch divide-x divide-rule border-t border-rule sm:border-t-0 sm:border-l">
                    <ThemeToggle className="px-4 py-3 sm:w-28 sm:justify-center sm:px-0" />
                    {user && (
                        <Link
                            href="/settings"
                            className="flex items-center px-4 py-3 transition-colors hover:bg-brand-tint hover:text-accent sm:w-28 sm:justify-center sm:px-0"
                        >
                            → <span className="ml-1.5 underline decoration-1 underline-offset-4">API settings</span>
                        </Link>
                    )}
                    <div className="flex items-center px-4 py-3 font-mono sm:w-28 sm:justify-center sm:px-0">
                        Rewind
                    </div>
                </div>
            </footer>
        </div>
    );
}
