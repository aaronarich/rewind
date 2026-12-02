import { Form, Head, Link } from '@inertiajs/react';
import BrandMark from '../../components/BrandMark';

interface Props {
    allow_registration: boolean;
}

export default function Login({ allow_registration }: Props) {
    return (
        <>
            <Head title="Sign in — Rewind" />
            <div className="flex min-h-screen items-center justify-center bg-white px-4 py-12 text-black">
                <div className="shadow-brand-hard w-full max-w-md rounded-2xl border-2 border-black bg-white p-8">
                    <div className="mb-8 flex items-center gap-3">
                        <BrandMark size="md" />
                        <div>
                            <h1 className="font-display text-2xl leading-tight font-extrabold tracking-tight text-black">
                                Sign in to Rewind<span className="text-brand">.</span>
                            </h1>
                            <p className="font-mono text-xs text-ink-muted">Listening log &amp; API tokens</p>
                        </div>
                    </div>

                    <Form action="/login" method="post" className="space-y-5">
                        {({ errors, processing }) => (
                            <>
                                <div>
                                    <label
                                        htmlFor="email"
                                        className="mb-1.5 block font-mono text-xs font-bold text-black uppercase"
                                    >
                                        Email
                                    </label>
                                    <input
                                        id="email"
                                        name="email"
                                        type="email"
                                        required
                                        autoComplete="email"
                                        className="w-full rounded-xl border-2 border-black bg-white px-3.5 py-2.5 text-sm text-black placeholder-ink-subtle transition-colors focus:border-brand focus:outline-none"
                                        placeholder="you@example.com"
                                    />
                                    {errors.email && (
                                        <p className="mt-1.5 text-xs font-medium text-red-600">{errors.email}</p>
                                    )}
                                </div>

                                <div>
                                    <label
                                        htmlFor="password"
                                        className="mb-1.5 block font-mono text-xs font-bold text-black uppercase"
                                    >
                                        Password
                                    </label>
                                    <input
                                        id="password"
                                        name="password"
                                        type="password"
                                        required
                                        autoComplete="current-password"
                                        className="w-full rounded-xl border-2 border-black bg-white px-3.5 py-2.5 text-sm text-black placeholder-ink-subtle transition-colors focus:border-brand focus:outline-none"
                                    />
                                    {errors.password && (
                                        <p className="mt-1.5 text-xs font-medium text-red-600">{errors.password}</p>
                                    )}
                                </div>

                                <label className="flex items-center gap-2 text-xs font-medium text-ink-muted">
                                    <input
                                        type="checkbox"
                                        name="remember"
                                        className="size-4 rounded border-2 border-black accent-brand"
                                    />
                                    Keep me signed in
                                </label>

                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="w-full cursor-pointer rounded-full border-2 border-brand bg-brand px-4 py-2.5 font-mono text-xs font-bold text-white transition-colors hover:border-brand-hover hover:bg-brand-hover disabled:opacity-50"
                                >
                                    {processing ? 'Signing in...' : 'Sign in →'}
                                </button>
                            </>
                        )}
                    </Form>

                    {allow_registration && (
                        <p className="mt-6 text-center text-xs text-ink-muted">
                            Need an account?{' '}
                            <Link href="/register" className="font-bold text-brand hover:underline">
                                Create one
                            </Link>
                        </p>
                    )}
                </div>
            </div>
        </>
    );
}
