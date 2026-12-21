import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { bayerThreshold, prefersReducedMotion } from '../lib/dither';

// Loading and empty states, the web counterpart of the iOS app's LoadingIndicators.swift. Nothing in the app
// spins: a wait is shown with the same Bayer dither the covers are drawn in.

const CELLS = Array.from({ length: 16 }, (_, index) => index);

/**
 * Rewind's loading mark: a 4×4 block of pixels that fills in Bayer threshold order and drains in the same order.
 * It takes the current text colour's place, so it reads on a cobalt button (`text-white`) as well as on paper.
 */
export function DitherLoader({
    size = 32,
    label = 'Loading',
    className = '',
}: {
    size?: number;
    /** Announced to screen readers; pass `null` where the surrounding control already says what is happening. */
    label?: string | null;
    className?: string;
}) {
    return (
        <span
            role={label ? 'status' : undefined}
            aria-label={label ?? undefined}
            aria-hidden={label ? undefined : true}
            className={`dither-loader ${className}`}
            style={{ '--dither-size': `${size}px` } as CSSProperties}
        >
            {CELLS.map((cell) => (
                <i key={cell} />
            ))}
        </span>
    );
}

const SWEEP_PIXEL = 2;
const SWEEP_SECONDS = 1.3;
const BRAND = [0x27, 0x32, 0xff];

/** Draws the sweep on `canvas` until the returned function is called. */
function runSweep(canvas: HTMLCanvasElement): () => void {
    const context = canvas.getContext('2d');
    if (!context) {
        return () => {};
    }

    const still = prefersReducedMotion();
    const started = performance.now();
    let frame = 0;
    let last = -Infinity;

    const draw = (now: number) => {
        if (!still) {
            frame = requestAnimationFrame(draw);
        }
        // Thirty frames a second is as smooth as a two-pixel grid can look.
        if (now - last < 32) {
            return;
        }
        last = now;

        const columns = Math.ceil(canvas.clientWidth / SWEEP_PIXEL);
        if (columns <= 0) {
            return;
        }
        if (canvas.width !== columns) {
            canvas.width = columns;
        }

        const image = context.createImageData(columns, 4);
        const progress = ((((now - started) / 1000 / SWEEP_SECONDS) % 1) + 1) % 1;
        // Overscan so the comet fully enters and leaves the strip.
        const head = progress * 1.7 - 0.2;

        for (let x = 0; x < columns; x++) {
            const behind = head - x / columns;
            // A long tail behind the head and a short ramp in front of it; Reduce Motion holds a flat 50%.
            const intensity = still ? 0.5 : behind >= 0 ? 1 - behind / 0.5 : 1 + behind / 0.06;
            if (intensity <= 0) {
                continue;
            }
            for (let y = 0; y < 4; y++) {
                if (bayerThreshold(x, y) < intensity) {
                    const index = (y * columns + x) * 4;
                    image.data[index] = BRAND[0];
                    image.data[index + 1] = BRAND[1];
                    image.data[index + 2] = BRAND[2];
                    image.data[index + 3] = 255;
                }
            }
        }
        context.putImageData(image, 0, 0);
    };

    frame = requestAnimationFrame(draw);

    return () => cancelAnimationFrame(frame);
}

/**
 * Indeterminate progress strip: a cobalt comet whose tail is an ordered-dither gradient, sweeping left to right.
 * Shown while something already on screen is being refreshed or replaced.
 */
export function DitherSweepBar({ className = '' }: { className?: string }) {
    const canvasRef = useRef<HTMLCanvasElement>(null);

    useEffect(() => (canvasRef.current ? runSweep(canvasRef.current) : undefined), []);

    return (
        <canvas
            ref={canvasRef}
            aria-hidden="true"
            width={1}
            height={4}
            className={`pointer-events-none block h-2 w-full [image-rendering:pixelated] ${className}`}
        />
    );
}

// A visit that answers this quickly would only make the bar flicker.
const PROGRESS_DELAY_MS = 140;

/**
 * The sweep bar for page visits, in place of Inertia's own progress bar. Background requests (polling,
 * prefetching) don't show it.
 */
export function NavigationProgress({ className = '' }: { className?: string }) {
    const [active, setActive] = useState(false);

    useEffect(() => {
        let pending = 0;
        let timer: ReturnType<typeof setTimeout> | undefined;

        const stopStart = router.on('start', (event) => {
            if (!event.detail.visit.showProgress) {
                return;
            }
            pending += 1;
            timer ??= setTimeout(() => setActive(true), PROGRESS_DELAY_MS);
        });
        const stopFinish = router.on('finish', (event) => {
            if (!event.detail.visit.showProgress) {
                return;
            }
            pending = Math.max(0, pending - 1);
            if (pending === 0) {
                clearTimeout(timer);
                timer = undefined;
                setActive(false);
            }
        });

        return () => {
            stopStart();
            stopFinish();
            clearTimeout(timer);
        };
    }, []);

    if (!active) {
        return null;
    }

    return (
        <div role="progressbar" aria-label="Loading page" className={`animate-fade ${className}`}>
            <DitherSweepBar />
        </div>
    );
}

/** The one empty state for bands and whole pages: a title, an optional line under it, and optional actions. */
export function EmptyBand({
    title,
    children,
    action,
    compact = false,
}: {
    title: string;
    /** A sentence of help under the title. */
    children?: ReactNode;
    action?: ReactNode;
    /** For an empty column inside a band, where the full-height version would leave a hole. */
    compact?: boolean;
}) {
    return (
        <div
            className={`flex flex-col items-center justify-center text-center ${compact ? 'px-4 py-10' : 'grow px-6 py-14'}`}
        >
            {/* A held dither stands where the content would be, so an empty band still looks deliberate. */}
            <span aria-hidden="true" className="dither-placeholder mb-4 size-9 border border-rule/15" />
            <p className="text-sm font-medium text-ink">{title}</p>
            {children && <p className="mt-1.5 max-w-sm text-xs leading-5 text-ink-muted">{children}</p>}
            {action && <div className="mt-4 flex flex-wrap justify-center gap-2">{action}</div>}
        </div>
    );
}
