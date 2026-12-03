import { useCallback, useEffect, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { createPortal } from 'react-dom';

/** A cover shown large and undithered over the page, for touch screens where there is no hover. */
function ArtworkLightbox({
    src,
    title,
    subtitle,
    onClose,
}: {
    src: string;
    title: string;
    subtitle?: string;
    onClose: () => void;
}) {
    const closeRef = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        closeRef.current?.focus({ preventScroll: true });

        // The page stays scrollable underneath, so a swipe both scrolls it and puts the cover away.
        const dismissals = ['touchmove', 'wheel', 'scroll'] as const;
        dismissals.forEach((type) => window.addEventListener(type, onClose, { passive: true }));

        return () => {
            dismissals.forEach((type) => window.removeEventListener(type, onClose));
            opener?.focus({ preventScroll: true });
        };
    }, [onClose]);

    const onKeyDown = (event: KeyboardEvent) => {
        if (event.key === 'Escape') {
            onClose();
        }
        // Close is the only control, so Tab has nowhere else it should go.
        if (event.key === 'Tab') {
            event.preventDefault();
        }
    };

    return createPortal(
        <div
            role="dialog"
            aria-modal="true"
            aria-label={`Cover: ${title}`}
            onClick={(event) => {
                // React events bubble through portals to whatever rendered this, which may itself open on click.
                event.stopPropagation();
                onClose();
            }}
            onKeyDown={onKeyDown}
            className="fixed inset-0 z-50 flex animate-fade cursor-zoom-out flex-col items-center justify-center gap-4 bg-paper/90 p-6"
        >
            <figure className="flex animate-pop flex-col items-center gap-3">
                <img
                    src={src}
                    alt={title}
                    className="aspect-square w-[min(86vw,62vh,30rem)] border border-rule bg-surface object-cover"
                />
                <figcaption className="max-w-[min(86vw,30rem)] text-center">
                    <p className="text-base font-medium text-ink">{title}</p>
                    {subtitle && <p className="mt-0.5 text-sm text-ink-muted">{subtitle}</p>}
                </figcaption>
            </figure>
            <button
                ref={closeRef}
                type="button"
                onClick={onClose}
                className="min-h-11 cursor-pointer border border-rule bg-paper px-5 font-mono text-xs text-ink transition-colors hover:bg-ink hover:text-paper focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
            >
                Close
            </button>
        </div>,
        document.body,
    );
}

/** `open` shows the cover large; a tap anywhere, a swipe, Escape or the Close button puts it away. */
export function useArtworkLightbox(src: string | null, title: string, subtitle?: string) {
    const [isOpen, setIsOpen] = useState(false);
    const close = useCallback(() => setIsOpen(false), []);
    const open = useCallback(() => setIsOpen(true), []);

    const lightbox =
        isOpen && src ? <ArtworkLightbox src={src} title={title} subtitle={subtitle} onClose={close} /> : null;

    return { open, lightbox };
}
