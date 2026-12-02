import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import BrandMark from '../components/BrandMark';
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
        <div className="min-h-screen bg-white text-black">
            <header className="sticky top-0 z-20 border-b-2 border-black bg-white/95 backdrop-blur-md">
                <div className="mx-auto flex h-16 max-w-5xl items-center justify-between gap-4 px-4 sm:px-6">
                    <div className="flex min-w-0 items-center gap-6 sm:gap-9">
                        <Link
                            href={user ? '/dashboard' : '/'}
                            className="group flex shrink-0 items-center gap-2.5 text-lg font-extrabold tracking-tight text-black"
                        >
                            <BrandMark size="md" />
                            <span>Rewind</span>
                        </Link>

                        {user && (
                            <nav aria-label="Primary" className="flex items-center gap-1.5 overflow-x-auto">
                                {navItems.map((item) => {
                                    const active = currentPath === item.href;
                                    return (
                                        <Link
                                            key={item.href}
                                            href={item.href}
                                            className={`rounded-full px-3.5 py-1 font-mono text-xs font-bold whitespace-nowrap transition-colors ${
                                                active
                                                    ? 'border-2 border-brand bg-brand text-white'
                                                    : 'border-2 border-transparent text-black hover:border-black'
                                            }`}
                                        >
                                            {item.label}
                                        </Link>
                                    );
                                })}
                            </nav>
                        )}
                    </div>

                    <div className="flex shrink-0 items-center gap-3">
                        {user ? (
                            <>
                                <span className="hidden rounded-full border border-black/20 px-2.5 py-0.5 font-mono text-xs text-black sm:inline">
                                    @{user.username}
                                </span>
                                <Link
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    className="cursor-pointer rounded-full border-2 border-black bg-white px-3.5 py-1 font-mono text-xs font-bold text-black transition-colors hover:bg-black hover:text-white"
                                >
                                    Sign out
                                </Link>
                            </>
                        ) : (
                            <Link
                                href="/login"
                                className="rounded-full border-2 border-black bg-brand px-4 py-1.5 font-mono text-xs font-bold text-white transition-transform hover:-translate-y-0.5 hover:bg-brand-hover"
                            >
                                Sign in →
                            </Link>
                        )}
                    </div>
                </div>
            </header>

            <main className="mx-auto max-w-5xl px-4 py-10 sm:px-6">
                {(typeof toast === 'string' || typeof status === 'string') && (
                    <div
                        role="status"
                        className="shadow-brand-hard mb-8 flex items-center gap-3 rounded-2xl border-2 border-black bg-white px-4 py-3 text-sm font-semibold text-black"
                    >
                        <span aria-hidden="true" className="size-2.5 shrink-0 rounded-full bg-brand" />
                        <span>{typeof toast === 'string' ? toast : status}</span>
                    </div>
                )}
                {children}
            </main>
        </div>
    );
}
