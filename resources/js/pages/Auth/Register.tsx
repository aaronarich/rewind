import { Form, Head, Link } from '@inertiajs/react';

export default function Register() {
    return (
        <>
            <Head title="Create account — Rewind" />
            <div className="flex min-h-screen items-center justify-center bg-zinc-950 px-4 py-12 text-zinc-100">
                <div className="w-full max-w-md rounded-2xl border border-zinc-800 bg-zinc-900/70 p-8 shadow-xl">
                    <div className="mb-6 flex items-center gap-3">
                        <div className="flex size-9 items-center justify-center rounded-full bg-gradient-to-br from-amber-400 to-rose-500 text-xs font-bold text-zinc-950">
                            RW
                        </div>
                        <div>
                            <h1 className="text-xl font-semibold text-white">Create your Rewind account</h1>
                            <p className="text-xs text-zinc-400">
                                Your username is used in your public website API URLs
                            </p>
                        </div>
                    </div>

                    <Form action="/register" method="post" className="space-y-4">
                        {({ errors, processing }) => (
                            <>
                                <div>
                                    <label htmlFor="name" className="mb-1.5 block text-xs font-medium text-zinc-300">
                                        Display name
                                    </label>
                                    <input
                                        id="name"
                                        name="name"
                                        type="text"
                                        required
                                        autoComplete="name"
                                        className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-amber-400 focus:outline-none"
                                        placeholder="Aaron"
                                    />
                                    {errors.name && <p className="mt-1.5 text-xs text-rose-400">{errors.name}</p>}
                                </div>

                                <div>
                                    <label
                                        htmlFor="username"
                                        className="mb-1.5 block text-xs font-medium text-zinc-300"
                                    >
                                        Username
                                    </label>
                                    <input
                                        id="username"
                                        name="username"
                                        type="text"
                                        required
                                        autoComplete="username"
                                        className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-amber-400 focus:outline-none"
                                        placeholder="aaron"
                                    />
                                    <p className="mt-1 text-[11px] text-zinc-500">
                                        Lowercase letters, numbers, hyphens, or underscores
                                    </p>
                                    {errors.username && <p className="mt-1 text-xs text-rose-400">{errors.username}</p>}
                                </div>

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
                                        autoComplete="new-password"
                                        className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white focus:border-amber-400 focus:outline-none"
                                    />
                                    {errors.password && (
                                        <p className="mt-1.5 text-xs text-rose-400">{errors.password}</p>
                                    )}
                                </div>

                                <div>
                                    <label
                                        htmlFor="password_confirmation"
                                        className="mb-1.5 block text-xs font-medium text-zinc-300"
                                    >
                                        Confirm password
                                    </label>
                                    <input
                                        id="password_confirmation"
                                        name="password_confirmation"
                                        type="password"
                                        required
                                        autoComplete="new-password"
                                        className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white focus:border-amber-400 focus:outline-none"
                                    />
                                </div>

                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="w-full cursor-pointer rounded-xl bg-amber-500 px-4 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-amber-400 disabled:opacity-50"
                                >
                                    {processing ? 'Creating account...' : 'Create account'}
                                </button>
                            </>
                        )}
                    </Form>

                    <p className="mt-6 text-center text-xs text-zinc-400">
                        Already have an account?{' '}
                        <Link href="/login" className="font-medium text-amber-400 hover:text-amber-300">
                            Sign in
                        </Link>
                    </p>
                </div>
            </div>
        </>
    );
}
