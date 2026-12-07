import { Form, Head, Link } from '@inertiajs/react';
import BrandMark from '../../components/BrandMark';
import { LINK_WASH } from '../../components/MusicLinks';
import SectionBand from '../../components/SectionBand';

export default function Register() {
    return (
        <>
            <Head title="Create account — Rewind" />
            <div className="flex min-h-screen flex-col bg-paper text-ink">
                <header className="border-b border-rule bg-paper">
                    <div className="flex min-h-12 w-full items-stretch justify-between">
                        <Link
                            href="/"
                            className="flex items-center gap-2.5 border-r border-rule px-4 text-sm font-medium text-ink transition-colors hover:bg-brand-tint hover:text-accent sm:px-5"
                        >
                            <BrandMark size="sm" />
                            <span>Rewind</span>
                        </Link>
                        <div className="flex items-center border-l border-rule px-4 font-mono text-xs text-ink-muted sm:px-5">
                            Registration
                        </div>
                    </div>
                </header>

                <main className="flex w-full grow flex-col">
                    <SectionBand label="Register" last>
                        <div className="flex grow items-center justify-center p-6 sm:p-10">
                            <div className="w-full max-w-md border border-rule bg-paper">
                                <div className="flex items-center justify-between border-b border-rule bg-brand px-5 py-3 text-white">
                                    <h1 className="text-sm font-medium">Create your Rewind account</h1>
                                    <span className="font-mono text-xs text-white/85">NEW</span>
                                </div>

                                <Form action="/register" method="post" className="space-y-4 p-6">
                                    {({ errors, processing }) => (
                                        <>
                                            <div>
                                                <label
                                                    htmlFor="name"
                                                    className="mb-1.5 block font-mono text-xs text-ink uppercase"
                                                >
                                                    Display name
                                                </label>
                                                <input
                                                    id="name"
                                                    name="name"
                                                    type="text"
                                                    required
                                                    autoComplete="name"
                                                    className="w-full border border-rule bg-paper px-3.5 py-2.5 text-sm text-ink placeholder-ink-subtle focus:bg-brand-tint focus:outline-none"
                                                    placeholder="Aaron"
                                                />
                                                {errors.name && (
                                                    <p className="mt-1.5 text-xs text-red-600">{errors.name}</p>
                                                )}
                                            </div>

                                            <div>
                                                <label
                                                    htmlFor="username"
                                                    className="mb-1.5 block font-mono text-xs text-ink uppercase"
                                                >
                                                    Username
                                                </label>
                                                <input
                                                    id="username"
                                                    name="username"
                                                    type="text"
                                                    required
                                                    autoComplete="username"
                                                    className="w-full border border-rule bg-paper px-3.5 py-2.5 text-sm text-ink placeholder-ink-subtle focus:bg-brand-tint focus:outline-none"
                                                    placeholder="aaron"
                                                />
                                                <p className="mt-1 font-mono text-xs text-ink-subtle">
                                                    Lowercase letters, numbers, hyphens, or underscores
                                                </p>
                                                {errors.username && (
                                                    <p className="mt-1.5 text-xs text-red-600">{errors.username}</p>
                                                )}
                                            </div>

                                            <div>
                                                <label
                                                    htmlFor="email"
                                                    className="mb-1.5 block font-mono text-xs text-ink uppercase"
                                                >
                                                    Email
                                                </label>
                                                <input
                                                    id="email"
                                                    name="email"
                                                    type="email"
                                                    required
                                                    autoComplete="email"
                                                    className="w-full border border-rule bg-paper px-3.5 py-2.5 text-sm text-ink placeholder-ink-subtle focus:bg-brand-tint focus:outline-none"
                                                    placeholder="you@example.com"
                                                />
                                                {errors.email && (
                                                    <p className="mt-1.5 text-xs text-red-600">{errors.email}</p>
                                                )}
                                            </div>

                                            <div>
                                                <label
                                                    htmlFor="password"
                                                    className="mb-1.5 block font-mono text-xs text-ink uppercase"
                                                >
                                                    Password
                                                </label>
                                                <input
                                                    id="password"
                                                    name="password"
                                                    type="password"
                                                    required
                                                    autoComplete="new-password"
                                                    className="w-full border border-rule bg-paper px-3.5 py-2.5 text-sm text-ink focus:bg-brand-tint focus:outline-none"
                                                />
                                                {errors.password && (
                                                    <p className="mt-1.5 text-xs text-red-600">{errors.password}</p>
                                                )}
                                            </div>

                                            <div>
                                                <label
                                                    htmlFor="password_confirmation"
                                                    className="mb-1.5 block font-mono text-xs text-ink uppercase"
                                                >
                                                    Confirm password
                                                </label>
                                                <input
                                                    id="password_confirmation"
                                                    name="password_confirmation"
                                                    type="password"
                                                    required
                                                    autoComplete="new-password"
                                                    className="w-full border border-rule bg-paper px-3.5 py-2.5 text-sm text-ink focus:bg-brand-tint focus:outline-none"
                                                />
                                            </div>

                                            <button
                                                type="submit"
                                                disabled={processing}
                                                className="w-full cursor-pointer border border-rule bg-brand px-4 py-2.5 text-sm font-medium text-white transition-colors hover:bg-brand-hover disabled:opacity-50"
                                            >
                                                {processing ? 'Creating account...' : '→ Create account'}
                                            </button>
                                        </>
                                    )}
                                </Form>

                                <div className="border-t border-rule px-6 py-3.5 text-xs text-ink-muted">
                                    Already have an account?{' '}
                                    <Link href="/login" className={`text-accent ${LINK_WASH}`}>
                                        Sign in
                                    </Link>
                                </div>
                            </div>
                        </div>
                    </SectionBand>
                </main>

                <footer className="mt-auto flex items-stretch justify-between border-t border-rule bg-paper text-xs text-ink">
                    <div className="flex items-center px-4 py-3 font-mono text-ink-muted sm:px-5">
                        Self-hosted · SQLite + ListenBrainz API
                    </div>
                    <div className="flex items-center border-l border-rule px-4 py-3 font-mono">Rewind</div>
                </footer>
            </div>
        </>
    );
}
