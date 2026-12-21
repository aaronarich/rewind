import { Link } from '@inertiajs/react';
import type { ButtonHTMLAttributes, ComponentProps, ReactNode } from 'react';
import { formatPlays, formatSource } from '../types/rewind';
import { DitherLoader } from './Dither';

// One set of small parts for every page, the web counterpart of the iOS app's Controls.swift. Reach for these
// before writing another bordered mono button, rank number or count chip by hand.

const TAG =
    'relative inline-flex h-8 shrink-0 items-center justify-center gap-1.5 border px-3 font-mono text-xs font-bold whitespace-nowrap uppercase transition-colors after:absolute after:inset-x-0 after:-inset-y-1.5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent';
const TAG_ENABLED =
    'cursor-pointer border-accent bg-brand-soft text-accent hover:bg-brand hover:text-white hover:border-brand';
const TAG_DISABLED = 'cursor-not-allowed border-rule/20 text-ink-subtle';

/**
 * Squared, bordered mono button for secondary actions inside bands: pager steps, Reset, All years. It is 32px tall
 * to sit in dense rows, and its hit area reaches 44px.
 */
export function TagButton({
    children,
    busy = false,
    className = '',
    disabled,
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { busy?: boolean }) {
    const off = disabled || busy;

    return (
        <button
            type="button"
            disabled={off}
            aria-busy={busy || undefined}
            className={`${TAG} ${off ? TAG_DISABLED : TAG_ENABLED} ${className}`}
            {...props}
        >
            {busy && <DitherLoader size={12} label={null} className="text-ink-subtle" />}
            {children}
        </button>
    );
}

/** A link that looks like a `TagButton`. */
export function TagLink({ className = '', ...props }: ComponentProps<typeof Link>) {
    return <Link className={`${TAG} ${TAG_ENABLED} ${className}`} {...props} />;
}

const BUTTON =
    'inline-flex shrink-0 cursor-pointer items-center justify-center gap-2.5 px-5 py-2.5 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-[-2px] disabled:cursor-not-allowed';
export const BUTTON_PRIMARY = `${BUTTON} bg-brand text-white hover:bg-brand-hover focus-visible:outline-white disabled:hover:bg-brand`;
export const BUTTON_SECONDARY = `${BUTTON} bg-paper text-ink hover:bg-ink hover:text-paper focus-visible:outline-accent disabled:hover:bg-paper disabled:hover:text-ink`;
export const BUTTON_DANGER = `${BUTTON} bg-paper text-ink hover:bg-red-600 hover:text-white focus-visible:outline-accent disabled:hover:bg-paper disabled:hover:text-ink`;

/**
 * A full-size button. While `busy` it keeps its width and label, shows the dither mark beside it and ignores
 * presses, so a slow request never looks like a dead click.
 */
export function Button({
    children,
    variant = 'primary',
    busy = false,
    className = '',
    disabled,
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: 'primary' | 'secondary' | 'danger'; busy?: boolean }) {
    const look = variant === 'primary' ? BUTTON_PRIMARY : variant === 'danger' ? BUTTON_DANGER : BUTTON_SECONDARY;

    return (
        <button
            type="button"
            disabled={disabled || busy}
            aria-busy={busy || undefined}
            className={`${look} ${className}`}
            {...props}
        >
            {busy && <DitherLoader size={14} label={null} className="text-current" />}
            {children}
        </button>
    );
}

/** `01`-style rank in a fixed-width column, so titles line up down a list. */
export function RankLabel({ rank, className = '' }: { rank: number; className?: string }) {
    return (
        <span
            className={`w-6 shrink-0 font-mono text-xs text-ink-subtle tabular-nums transition-colors group-hover:text-accent ${className}`}
        >
            {String(rank).padStart(2, '0')}
        </span>
    );
}

/** Bordered cobalt play-count chip at the end of a ranked row. */
export function PlayCountBadge({ plays }: { plays: number }) {
    return (
        <span
            title={formatPlays(plays)}
            className="min-w-10 shrink-0 border border-accent bg-brand-soft px-2 py-0.5 text-center font-mono text-xs font-medium text-accent tabular-nums"
        >
            <span className="sr-only">{formatPlays(plays)}</span>
            <span aria-hidden="true">{plays.toLocaleString()}</span>
        </span>
    );
}

/** A bar scaled against the top item of a ranking. */
export function ProportionBar({ value, peak, className = 'h-2' }: { value: number; peak: number; className?: string }) {
    const fraction = peak > 0 ? Math.min(1, Math.max(0.02, value / peak)) : 0;

    return (
        <div aria-hidden="true" className={`w-full overflow-hidden bg-brand-soft ${className}`}>
            {/* Scaled rather than resized, so a changing chart animates without laying the row out again. */}
            <div
                className="size-full origin-left bg-accent transition-transform duration-300 motion-reduce:transition-none"
                style={{ transform: `scaleX(${fraction})` }}
            />
        </div>
    );
}

/** Hairline mono tag naming where a play came from (`apple_music` reads `APPLE MUSIC`). */
export function SourceTag({ source, className = '' }: { source: string; className?: string }) {
    return (
        <span
            className={`border border-rule/20 px-1.5 py-0.5 font-mono text-[10px] leading-none tracking-wide whitespace-nowrap text-ink-muted uppercase ${className}`}
        >
            {formatSource(source)}
        </span>
    );
}

/** The strip that names a band: a heading, an optional mono note beside it, and something at the far end. */
export function BandHeading({
    title,
    note,
    children,
}: {
    title: ReactNode;
    /** Small print after the title, such as `top 100 of 240`. */
    note?: ReactNode;
    /** The far end of the strip: a column label, a link or a control. */
    children?: ReactNode;
}) {
    return (
        <div className="flex min-h-12 flex-wrap items-center justify-between gap-x-4 gap-y-1 border-b border-rule px-5 py-2.5 sm:px-6">
            <h2 className="text-base font-medium text-ink">
                {title}
                {note && <span className="ml-2 font-mono text-xs font-normal text-ink-muted">{note}</span>}
            </h2>
            {typeof children === 'string' ? <ColumnLabel>{children}</ColumnLabel> : children}
        </div>
    );
}

/** The uppercase mono label over a column of numbers. */
export function ColumnLabel({ children }: { children: ReactNode }) {
    return <span className="font-mono text-xs text-ink-muted uppercase">{children}</span>;
}

export interface Metric {
    label: string;
    value: string;
    accent?: boolean;
}

/** One headline number under its uppercase mono label. */
export function MetricCell({
    metric,
    className = '',
    compact = false,
}: {
    metric: Metric;
    className?: string;
    /** For values that are words or dates rather than a short number. */
    compact?: boolean;
}) {
    const tone = metric.accent ? 'text-accent' : 'text-ink';

    return (
        <div className={`flex min-w-0 flex-col justify-between p-5 sm:p-6 ${className}`}>
            <dt className={`font-mono text-xs uppercase ${metric.accent ? 'text-accent' : 'text-ink-muted'}`}>
                {metric.label}
            </dt>
            <dd
                className={`mt-6 font-normal tracking-tight tabular-nums ${tone} ${
                    compact ? 'text-2xl leading-10 sm:text-3xl' : 'text-3xl leading-10 sm:text-4xl'
                }`}
            >
                {/* Keyed by its text, so a number that changes ticks into place instead of swapping silently. */}
                <span key={metric.value} className="inline-block animate-tick motion-reduce:animate-none">
                    {metric.value}
                </span>
            </dd>
        </div>
    );
}

// A 2×2 block on phones and one row of four from `sm` up, ruled the same way wherever it appears.
const METRIC_RULES = [
    'border-b border-rule sm:border-b-0',
    'border-b border-l border-rule sm:border-b-0 sm:border-l-0',
    '',
    'border-l border-rule sm:border-l-0',
];

/** Four headline numbers: the Overview band and the top of every artist, album and track page. */
export function MetricGrid({ metrics, className = '' }: { metrics: Metric[]; className?: string }) {
    return (
        <dl className={`grid grow grid-cols-2 sm:grid-cols-4 sm:divide-x sm:divide-rule ${className}`}>
            {metrics.map((metric, index) => (
                <MetricCell
                    key={metric.label}
                    metric={metric}
                    className={METRIC_RULES[index] ?? ''}
                    // Dates and durations run longer than counts.
                    compact={metric.value.length > 7}
                />
            ))}
        </dl>
    );
}
