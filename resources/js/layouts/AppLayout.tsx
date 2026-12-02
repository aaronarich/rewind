import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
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
        <div className="min-h-screen bg-zinc-950 text-zinc-100 selection:bg-amber-500/30 selection:text-amber-100">
            <header className="sticky top-0 z-20 border-b border-zinc-800/80 bg-zinc-950/85 backdrop-blur-md">
                <div className="mx-auto flex h-16 max-w-6xl items-center justify-between px-4 sm:px-6">
                    <div className="flex items-center gap-8">
                        <Link
                            href={user ? '/dashboard' : '/'}
                            className="flex items-center gap-2.5 text-lg font-semibold tracking-tight text-white"
                        >
                            <span className="flex size-8 items-center justify-center rounded-full bg-gradient-to-br from-amber-400 to-rose-500 text-xs font-bold text-zinc-950 shadow-sm">
                                RW
                            </span>
                            <span>Rewind</span>
                        </Link>

                        {user && (
                            <nav className="flex items-center gap-1">
                                {navItems.map((item) => {
                                    const active = currentPath === item.href;
                                    return (
                                        <Link
                                            key={item.href}
                                            href={item.href}
                                            className={`rounded-lg px-3 py-1.5 text-sm font-medium transition-colors ${
                                                active
                                                    ? 'bg-zinc-800 text-white'
                                                    : 'text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200'
                                            }`}
                                        >
                                            {item.label}
                                        </Link>
                                    );
                                })}
                            </nav>
                        )}
                    </div>

                    <div className="flex items-center gap-4">
                        {user ? (
                            <>
                                <span className="hidden text-sm text-zinc-400 sm:inline">@{user.username}</span>
                                <Link
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    className="cursor-pointer rounded-lg border border-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-300 transition-colors hover:border-zinc-700 hover:bg-zinc-900 hover:text-white"
                                >
                                    Sign out
                                </Link>
                            </>
                        ) : (
                            <Link
                                href="/login"
                                className="rounded-lg bg-amber-500 px-3.5 py-1.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-amber-400"
                            >
                                Sign in
                            </Link>
                        )}
                    </div>
                </div>
            </header>

            <main className="mx-auto max-w-6xl px-4 py-8 sm:px-6">
                {(typeof toast === 'string' || typeof status === 'string') && (
                    <div
                        role="status"
                        className="mb-6 flex items-center justify-between rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-sm text-emerald-200"
                    >
                        <span>{typeof toast === 'string' ? toast : status}</span>
                    </div>
                )}
                {children}
            </main>
        </div>
    );
}
