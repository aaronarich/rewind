import { Form, Head, Link } from '@inertiajs/react';
import { Button } from '../../components/Controls';
import { AuthCard, Field } from '../../components/Forms';
import { LINK_WASH } from '../../components/MusicLinks';
import SectionBand from '../../components/SectionBand';
import AppLayout from '../../layouts/AppLayout';

export default function Register() {
    return (
        <>
            <Head title="Create account — Rewind" />

            <SectionBand label="Register" last>
                <AuthCard
                    title="Create your Rewind account"
                    tag="NEW"
                    footer={
                        <>
                            Already have an account?{' '}
                            <Link href="/login" className={`text-accent ${LINK_WASH}`}>
                                Sign in
                            </Link>
                        </>
                    }
                >
                    <Form action="/register" method="post" className="space-y-4 p-6">
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Display name"
                                    name="name"
                                    type="text"
                                    required
                                    autoComplete="name"
                                    placeholder="Aaron"
                                    error={errors.name}
                                />
                                <Field
                                    label="Username"
                                    name="username"
                                    type="text"
                                    required
                                    autoComplete="username"
                                    placeholder="aaron"
                                    hint="Lowercase letters, numbers, hyphens, or underscores"
                                    error={errors.username}
                                />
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
                                    autoComplete="new-password"
                                    error={errors.password}
                                />
                                <Field
                                    label="Confirm password"
                                    name="password_confirmation"
                                    type="password"
                                    required
                                    autoComplete="new-password"
                                />

                                <Button type="submit" busy={processing} className="w-full border border-rule">
                                    → Create account
                                </Button>
                            </>
                        )}
                    </Form>
                </AuthCard>
            </SectionBand>
        </>
    );
}

Register.layout = AppLayout;
