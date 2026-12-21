import { useSyncExternalStore } from 'react';

const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
    listeners.add(listener);

    return () => listeners.delete(listener);
}

// The inline script in app.html applies the theme before first paint, so the class on <html> is the truth.
function isDark() {
    return document.documentElement.classList.contains('dark');
}

/** Switches between the light and dark themes; the choice is remembered, and the system theme is used until one is made. */
export default function ThemeToggle({ className = '' }: { className?: string }) {
    const dark = useSyncExternalStore(subscribe, isDark, () => false);

    function toggle() {
        const next = !dark;
        document.documentElement.classList.toggle('dark', next);
        try {
            localStorage.setItem('theme', next ? 'dark' : 'light');
        } catch {
            // Private browsing can refuse storage; the theme still applies for this visit.
        }
        listeners.forEach((listener) => listener());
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
