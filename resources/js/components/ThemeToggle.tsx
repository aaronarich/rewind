import { useSyncExternalStore } from 'react';
import type { MouseEvent } from 'react';
import { finishWipe, floodFrom } from '../lib/pixelField';
import { whimsical } from '../lib/whimsy';

const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
    listeners.add(listener);

    return () => listeners.delete(listener);
}

// The inline script in app.html applies the theme before first paint, so the class on <html> is the truth.
function isDark() {
    return document.documentElement.classList.contains('dark');
}

// --color-paper in each theme. The wipe needs the next theme's before that theme is on.
const PAPER: Record<'light' | 'dark', [number, number, number]> = { light: [255, 255, 255], dark: [10, 10, 11] };

function apply(dark: boolean) {
    document.documentElement.classList.toggle('dark', dark);
    try {
        localStorage.setItem('theme', dark ? 'dark' : 'light');
    } catch {
        // Private browsing can refuse storage; the theme still applies for this visit.
    }
    listeners.forEach((listener) => listener());
}

/**
 * Switches between the light and dark themes; the choice is remembered, and the system theme is used until one is
 * made. With whimsy on, the new theme spreads across the page from the button in dither order.
 */
export default function ThemeToggle({ className = '' }: { className?: string }) {
    const dark = useSyncExternalStore(subscribe, isDark, () => false);

    function toggle(event: MouseEvent<HTMLButtonElement>) {
        // A second press while the first is still spreading settles that one first, then goes back.
        finishWipe();
        const next = !isDark();
        const box = event.currentTarget.getBoundingClientRect();
        const spreading =
            whimsical() &&
            floodFrom(box.left + box.width / 2, box.top + box.height / 2, PAPER[next ? 'dark' : 'light'], () =>
                apply(next),
            );
        if (!spreading) {
            apply(next);
        }
    }

    return (
        <button
            type="button"
            onClick={toggle}
            aria-pressed={dark}
            aria-label="Dark theme"
            className={`flex cursor-pointer items-center gap-2 font-mono transition-colors hover:bg-brand-tint hover:text-accent focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent ${className}`}
        >
            <span aria-hidden="true" className={`size-2.5 border border-current ${dark ? 'bg-current' : ''}`} />
            {dark ? 'Dark' : 'Light'}
        </button>
    );
}
