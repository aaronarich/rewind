import { Form, Head, Link } from '@inertiajs/react';

interface Props {
    allow_registration: boolean;
}

export default function Login({ allow_registration }: Props) {
    return (
        <>
            <Head title="Sign in — Rewind" />
            <div className="flex min-h-screen items-center justify-center bg-zinc-950 px-4 py-12 text-zinc-100">
                <div className="w-full max-w-md rounded-2xl border border-zinc-800 bg-zinc-900/70 p-8 shadow-xl">
                    <div className="mb-6 flex items-center gap-3">
                        <div className="flex size-9 items-center justify-center rounded-full bg-gradient-to-br from-amber-400 to-rose-500 text-xs font-bold text-zinc-950">
                            RW
                        </div>
                        <div>
                            <h1 className="text-xl font-semibold text-white">Sign in to Rewind</h1>
                            <p className="text-xs text-zinc-400">Access your scrobble dashboard and API tokens</p>
                        </div>
                    </div>

                    <Form action="/login" method="post" className="space-y-4">
                        {({ errors, processing }) => (
                            <>
                                <div>
                                    <label htmlFor="email" className="mb-1.5 block text-xs font-medium text-zinc-300">
                                        Email
                                    </label>
                                    <input
                                        id="email"
                                        name="email"
                                        type="email"
                                        required
                                        autoComplete="email"
                                        className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-amber-400 focus:outline-none"
                                        placeholder="you@example.com"
                                    />
                                    {errors.email && <p className="mt-1.5 text-xs text-rose-400">{errors.email}</p>}
                                </div>

                                <div>
                                    <label
                                        htmlFor="password"
                                        className="mb-1.5 block text-xs font-medium text-zinc-300"
                                    >
                                        Password
                                    </label>
                                    <input
                                        id="password"
                                        name="password"
                                        type="password"
                                        required
                                        autoComplete="current-password"
                                        className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-amber-400 focus:outline-none"
                                    />
                                    {errors.password && (
                                        <p className="mt-1.5 text-xs text-rose-400">{errors.password}</p>
                                    )}
                                </div>

                                <label className="flex items-center gap-2 text-xs text-zinc-400">
                                    <input
                                        type="checkbox"
                                        name="remember"
                                        className="rounded border-zinc-700 bg-zinc-950 text-amber-500 focus:ring-amber-500"
                                    />
                                    Keep me signed in
                                </label>

                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="w-full cursor-pointer rounded-xl bg-amber-500 px-4 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-amber-400 disabled:opacity-50"
                                >
                                    {processing ? 'Signing in...' : 'Sign in'}
                                </button>
                            </>
                        )}
                    </Form>

                    {allow_registration && (
                        <p className="mt-6 text-center text-xs text-zinc-400">
                            Need an account?{' '}
                            <Link href="/register" className="font-medium text-amber-400 hover:text-amber-300">
                                Create one
                            </Link>
                        </p>
                    )}
                </div>
            </div>
        </>
    );
}
