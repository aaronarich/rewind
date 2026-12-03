import { useLayoutEffect, useRef, useState } from 'react';
import type { PointerEvent } from 'react';
import { createPortal } from 'react-dom';
import { useArtworkLightbox } from './ArtworkLightbox';
import DitheredImage from './DitheredImage';

const PREVIEW_SIZE = 224;
const CURSOR_GAP = 14;

/** The undithered cover, floating beside the cursor while a thumbnail is hovered. */
function useCursorPreview(src: string | null) {
    const [open, setOpen] = useState(false);
    const boxRef = useRef<HTMLDivElement>(null);
    const cursor = useRef({ x: 0, y: 0 });

    // Moves the box directly instead of through state, so tracking the cursor never re-renders the row.
    const place = () => {
        const box = boxRef.current;
        if (!box) {
            return;
        }
        const { x, y } = cursor.current;
        const reach = PREVIEW_SIZE + CURSOR_GAP;
        // Flip to the other side of the cursor rather than run off the window.
        const left = x + reach > window.innerWidth ? x - reach : x + CURSOR_GAP;
        const top = y + reach > window.innerHeight ? Math.max(0, y - reach) : y + CURSOR_GAP;
        box.style.transform = `translate(${left}px, ${top}px)`;
    };

    useLayoutEffect(() => {
        if (open) {
            place();
        }
    });

    const track = (event: PointerEvent) => {
        // Touch has no cursor to follow, and the preview would sit under the finger.
        if (event.pointerType !== 'mouse') {
            return;
        }
        cursor.current = { x: event.clientX, y: event.clientY };
        if (open) {
            place();
        } else {
            setOpen(true);
        }
    };

    const preview =
        open && src
            ? createPortal(
                  <div ref={boxRef} className="pointer-events-none fixed top-0 left-0 z-50">
                      <img
                          src={src}
                          alt=""
                          width={PREVIEW_SIZE}
                          height={PREVIEW_SIZE}
                          className="block origin-top-left animate-pop border border-rule bg-surface object-cover"
                          style={{ width: PREVIEW_SIZE, height: PREVIEW_SIZE }}
                      />
                  </div>,
                  document.body,
              )
            : null;

    const close = () => setOpen(false);

    return { preview, close, handlers: { onPointerEnter: track, onPointerMove: track, onPointerLeave: close } };
}

// Spotify serves each cover at several sizes behind one id; thumbnails only need the 300px one, not the 640px default.
function thumbnail(src: string): string {
    return src.replace('i.scdn.co/image/ab67616d0000b273', 'i.scdn.co/image/ab67616d00001e02');
}

export default function TrackArtwork({
    src,
    alt,
    artist,
    size = 'sm',
    accent = false,
}: {
    src: string | null;
    alt: string;
    /** Shown under the cover when it is opened large. */
    artist?: string;
    size?: 'sm' | 'lg';
    accent?: boolean;
}) {
    const dims = size === 'lg' ? 'size-20' : 'size-10';
    const { preview, close, handlers } = useCursorPreview(src);
    const { open, lightbox } = useArtworkLightbox(src, alt, artist);

    if (src) {
        return (
            <>
                <button
                    type="button"
                    aria-label={`View cover: ${alt}`}
                    onClick={() => {
                        close();
                        open();
                    }}
                    className="block shrink-0 cursor-zoom-in focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
                    {...handlers}
                >
                    <DitheredImage
                        src={thumbnail(src)}
                        alt=""
                        pixels={size === 'lg' ? 56 : 32}
                        reveal={false}
                        className={`${dims} border border-rule`}
                    />
                    {preview}
                </button>
                {lightbox}
            </>
        );
    }

    return (
        <div
            aria-hidden="true"
            className={`${dims} flex shrink-0 items-center justify-center border border-rule ${
                accent ? 'bg-brand text-white' : 'bg-paper text-ink'
            }`}
        >
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.5"
                className={size === 'lg' ? 'size-8' : 'size-4'}
            >
                <rect x="4" y="4" width="16" height="16" />
                <circle cx="12" cy="12" r="4.5" />
                <circle cx="12" cy="12" r="1" fill="currentColor" />
            </svg>
        </div>
    );
}
