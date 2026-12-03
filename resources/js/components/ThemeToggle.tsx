import { useEffect, useState } from 'react';

/** Switches between the light and dark themes; the choice is remembered, and the system theme is used until one is made. */
export default function ThemeToggle({ className = '' }: { className?: string }) {
    // The inline script in app.html has already applied the theme, so read it back after mount.
    const [dark, setDark] = useState(false);

    useEffect(() => {
        setDark(document.documentElement.classList.contains('dark'));
    }, []);

    function toggle() {
        const next = !dark;
        document.documentElement.classList.toggle('dark', next);
        try {
            localStorage.setItem('theme', next ? 'dark' : 'light');
        } catch {
            // Private browsing can refuse storage; the theme still applies for this visit.
        }
        setDark(next);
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
