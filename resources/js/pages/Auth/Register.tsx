import { Form, Head, Link } from '@inertiajs/react';
import BrandMark from '../../components/BrandMark';

export default function Register() {
    return (
        <>
            <Head title="Create account — Rewind" />
            <div className="flex min-h-screen items-center justify-center bg-white px-4 py-12 text-black">
                <div className="shadow-brand-hard w-full max-w-md rounded-2xl border-2 border-black bg-white p-8">
                    <div className="mb-8 flex items-center gap-3">
                        <BrandMark size="md" />
                        <div>
                            <h1 className="font-display text-2xl leading-tight font-extrabold tracking-tight text-black">
                                Create account<span className="text-brand">.</span>
                            </h1>
                            <p className="font-mono text-xs text-ink-muted">Username powers your public API URLs</p>
                        </div>
                    </div>

                    <Form action="/register" method="post" className="space-y-4">
                        {({ errors, processing }) => (
                            <>
                                <div>
                                    <label
                                        htmlFor="name"
                                        className="mb-1.5 block font-mono text-xs font-bold text-black uppercase"
                                    >
                                        Display name
                                    </label>
                                    <input
                                        id="name"
                                        name="name"
                                        type="text"
                                        required
                                        autoComplete="name"
                                        className="w-full rounded-xl border-2 border-black bg-white px-3.5 py-2.5 text-sm text-black placeholder-ink-subtle transition-colors focus:border-brand focus:outline-none"
                                        placeholder="Aaron"
                                    />
                                    {errors.name && (
                                        <p className="mt-1.5 text-xs font-medium text-red-600">{errors.name}</p>
                                    )}
                                </div>

                                <div>
                                    <label
                                        htmlFor="username"
                                        className="mb-1.5 block font-mono text-xs font-bold text-black uppercase"
                                    >
                                        Username
                                    </label>
                                    <input
                                        id="username"
                                        name="username"
                                        type="text"
                                        required
                                        autoComplete="username"
                                        className="w-full rounded-xl border-2 border-black bg-white px-3.5 py-2.5 text-sm text-black placeholder-ink-subtle transition-colors focus:border-brand focus:outline-none"
                                        placeholder="aaron"
                                    />
                                    <p className="mt-1 font-mono text-xs text-ink-subtle">
                                        Lowercase letters, numbers, hyphens, or underscores
                                    </p>
                                    {errors.username && (
                                        <p className="mt-1.5 text-xs font-medium text-red-600">{errors.username}</p>
                                    )}
                                </div>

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
                                        autoComplete="new-password"
                                        className="w-full rounded-xl border-2 border-black bg-white px-3.5 py-2.5 text-sm text-black transition-colors focus:border-brand focus:outline-none"
                                    />
                                    {errors.password && (
                                        <p className="mt-1.5 text-xs font-medium text-red-600">{errors.password}</p>
                                    )}
                                </div>

                                <div>
                                    <label
                                        htmlFor="password_confirmation"
                                        className="mb-1.5 block font-mono text-xs font-bold text-black uppercase"
                                    >
                                        Confirm password
                                    </label>
                                    <input
                                        id="password_confirmation"
                                        name="password_confirmation"
                                        type="password"
                                        required
                                        autoComplete="new-password"
                                        className="w-full rounded-xl border-2 border-black bg-white px-3.5 py-2.5 text-sm text-black transition-colors focus:border-brand focus:outline-none"
                                    />
                                </div>

                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="w-full cursor-pointer rounded-full border-2 border-brand bg-brand px-4 py-2.5 font-mono text-xs font-bold text-white transition-colors hover:border-brand-hover hover:bg-brand-hover disabled:opacity-50"
                                >
                                    {processing ? 'Creating account...' : 'Create account →'}
                                </button>
                            </>
                        )}
                    </Form>

                    <p className="mt-6 text-center text-xs text-ink-muted">
                        Already have an account?{' '}
                        <Link href="/login" className="font-bold text-brand hover:underline">
                            Sign in
                        </Link>
                    </p>
                </div>
            </div>
        </>
    );
}
