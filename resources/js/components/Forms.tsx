import type { InputHTMLAttributes, ReactNode } from 'react';

const INPUT =
    'w-full border border-rule bg-paper px-3.5 py-2.5 text-sm text-ink placeholder-ink-subtle focus:bg-brand-tint focus:outline-none aria-invalid:border-red-600';

/** A labelled text input with its hint and validation error, for the sign-in and registration cards. */
export function Field({
    label,
    name,
    hint,
    error,
    ...props
}: InputHTMLAttributes<HTMLInputElement> & { label: string; name: string; hint?: string; error?: string }) {
    const described = [hint && `${name}-hint`, error && `${name}-error`].filter(Boolean).join(' ') || undefined;

    return (
        <div>
            <label htmlFor={name} className="mb-1.5 block font-mono text-xs text-ink uppercase">
                {label}
            </label>
            <input
                id={name}
                name={name}
                aria-invalid={error ? true : undefined}
                aria-describedby={described}
                className={INPUT}
                {...props}
            />
            {hint && (
                <p id={`${name}-hint`} className="mt-1 font-mono text-xs text-ink-subtle">
                    {hint}
                </p>
            )}
            {error && (
                <p id={`${name}-error`} className="mt-1.5 text-xs text-red-600">
                    {error}
                </p>
            )}
        </div>
    );
}

/** The bordered card with a cobalt title bar that holds a sign-in or registration form. */
export function AuthCard({
    title,
    tag,
    children,
    footer,
}: {
    title: string;
    tag: string;
    children: ReactNode;
    footer?: ReactNode;
}) {
    return (
        <div className="flex grow items-center justify-center p-6 sm:p-10">
            <div className="w-full max-w-md border border-rule bg-paper">
                <div className="flex items-center justify-between border-b border-rule bg-brand px-5 py-3 text-white">
                    <h1 className="text-sm font-medium">{title}</h1>
                    <span className="font-mono text-xs text-white/85">{tag}</span>
                </div>
                {children}
                {footer && <div className="border-t border-rule px-6 py-3.5 text-xs text-ink-muted">{footer}</div>}
            </div>
        </div>
    );
}
