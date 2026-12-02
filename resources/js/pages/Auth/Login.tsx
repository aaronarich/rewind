import { Form, Head, Link } from '@inertiajs/react';
import BrandMark from '../../components/BrandMark';
import SectionBand from '../../components/SectionBand';

interface Props {
    allow_registration: boolean;
}

export default function Login({ allow_registration }: Props) {
    return (
        <>
            <Head title="Sign in — Rewind" />
            <div className="flex min-h-screen flex-col bg-white text-black">
                <header className="border-b border-black bg-white">
                    <div className="flex min-h-12 w-full items-stretch justify-between">
                        <Link
                            href="/"
                            className="flex items-center gap-2.5 border-r border-black px-4 text-sm font-medium text-black transition-colors hover:text-brand sm:px-5"
                        >
                            <BrandMark size="sm" />
                            <span className="underline decoration-1 underline-offset-4">Rewind</span>
                        </Link>
                        <div className="flex items-center border-l border-black px-4 font-mono text-xs text-ink-muted sm:px-5">
                            Authentication
                        </div>
                    </div>
                </header>

                <main className="flex w-full grow flex-col">
                    <SectionBand label="Sign in" last>
                        <div className="flex grow items-center justify-center p-6 sm:p-10">
                            <div className="w-full max-w-md border border-black bg-white">
                                <div className="flex items-center justify-between border-b border-black bg-brand px-5 py-3 text-white">
                                    <h1 className="text-sm font-medium">Sign in to Rewind</h1>
                                    <span className="font-mono text-xs text-white/85">AUTH</span>
                                </div>

                                <Form action="/login" method="post" className="space-y-5 p-6">
                                    {({ errors, processing }) => (
                                        <>
                                            <div>
                                                <label
                                                    htmlFor="email"
                                                    className="mb-1.5 block font-mono text-xs text-black uppercase"
                                                >
                                                    Email
                                                </label>
                                                <input
                                                    id="email"
                                                    name="email"
                                                    type="email"
                                                    required
                                                    autoComplete="email"
                                                    className="w-full border border-black bg-white px-3.5 py-2.5 text-sm text-black placeholder-ink-subtle focus:bg-brand-tint focus:outline-none"
                                                    placeholder="you@example.com"
                                                />
                                                {errors.email && (
                                                    <p className="mt-1.5 text-xs text-red-600">{errors.email}</p>
                                                )}
                                            </div>

                                            <div>
                                                <label
                                                    htmlFor="password"
                                                    className="mb-1.5 block font-mono text-xs text-black uppercase"
                                                >
                                                    Password
                                                </label>
                                                <input
                                                    id="password"
                                                    name="password"
                                                    type="password"
                                                    required
                                                    autoComplete="current-password"
                                                    className="w-full border border-black bg-white px-3.5 py-2.5 text-sm text-black focus:bg-brand-tint focus:outline-none"
                                                />
                                                {errors.password && (
                                                    <p className="mt-1.5 text-xs text-red-600">{errors.password}</p>
                                                )}
                                            </div>

                                            <label className="flex items-center gap-2 text-xs text-ink-muted">
                                                <input
                                                    type="checkbox"
                                                    name="remember"
                                                    className="size-4 border border-black accent-brand"
                                                />
                                                Keep me signed in
                                            </label>

                                            <button
                                                type="submit"
                                                disabled={processing}
                                                className="w-full cursor-pointer border border-black bg-brand px-4 py-2.5 text-sm font-medium text-white transition-colors hover:bg-brand-hover disabled:opacity-50"
                                            >
                                                {processing ? 'Signing in...' : '→ Sign in'}
                                            </button>
                                        </>
                                    )}
                                </Form>

                                {allow_registration && (
                                    <div className="border-t border-black px-6 py-3.5 text-xs text-ink-muted">
                                        Need an account?{' '}
                                        <Link href="/register" className="text-brand underline underline-offset-4">
                                            Create one
                                        </Link>
                                    </div>
                                )}
                            </div>
                        </div>
                    </SectionBand>
                </main>

                <footer className="mt-auto flex items-stretch justify-between border-t border-black bg-white text-xs text-black">
                    <div className="flex items-center px-4 py-3 font-mono text-ink-muted sm:px-5">
                        Self-hosted · SQLite + ListenBrainz API
                    </div>
                    <div className="flex items-center border-l border-black px-4 py-3 font-mono">Rewind</div>
                </footer>
            </div>
        </>
    );
}
