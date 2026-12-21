import { Form, Head, Link } from '@inertiajs/react';
import { Button } from '../../components/Controls';
import { AuthCard, Field } from '../../components/Forms';
import { LINK_WASH } from '../../components/MusicLinks';
import SectionBand from '../../components/SectionBand';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    allow_registration: boolean;
}

export default function Login({ allow_registration }: Props) {
    return (
        <>
            <Head title="Sign in — Rewind" />

            <SectionBand label="Sign in" last>
                <AuthCard
                    title="Sign in to Rewind"
                    tag="AUTH"
                    footer={
                        allow_registration && (
                            <>
                                Need an account?{' '}
                                <Link href="/register" className={`text-accent ${LINK_WASH}`}>
                                    Create one
                                </Link>
                            </>
                        )
                    }
                >
                    <Form action="/login" method="post" className="space-y-5 p-6">
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Email"
                                    name="email"
                                    type="email"
                                    required
                                    autoComplete="email"
                                    placeholder="you@example.com"
                                    error={errors.email}
                                />
                                <Field
                                    label="Password"
                                    name="password"
                                    type="password"
                                    required
                                    autoComplete="current-password"
                                    error={errors.password}
                                />

                                <label className="flex items-center gap-2 text-xs text-ink-muted">
                                    <input
                                        type="checkbox"
                                        name="remember"
                                        className="size-4 border border-rule accent-brand"
                                    />
                                    Keep me signed in
                                </label>

                                <Button type="submit" busy={processing} className="w-full border border-rule">
                                    → Sign in
                                </Button>
                            </>
                        )}
                    </Form>
                </AuthCard>
            </SectionBand>
        </>
    );
}

Login.layout = AppLayout;
