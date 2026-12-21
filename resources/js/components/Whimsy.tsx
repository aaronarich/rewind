import { useEffect, useRef } from 'react';
import type { MouseEvent, PointerEvent } from 'react';
import { attachPixelField, confetti, setTracking } from '../lib/pixelField';
import {
    announce,
    setWhimsy,
    toggleGameBoy,
    useMotionReduced,
    useNotice,
    useWhimsical,
    whimsical,
} from '../lib/whimsy';

/** The pixel field, the corner notice and the Konami code: everything playful that belongs to no one page. */
export function WhimsyLayer() {
    return useWhimsical() ? <Layer /> : null;
}

function Layer() {
    const fieldRef = useRef<HTMLCanvasElement>(null);
    const notice = useNotice();

    useEffect(() => (fieldRef.current ? attachPixelField(fieldRef.current) : undefined), []);
    useKonamiCode(toggleGameBoy);

    return (
        <>
            <canvas
                ref={fieldRef}
                aria-hidden="true"
                className="pointer-events-none fixed top-0 left-0 z-40 max-w-none [image-rendering:pixelated]"
            />
            <div role="status" className="pointer-events-none fixed bottom-5 left-5 z-40">
                {notice && (
                    <p
                        key={notice}
                        className="animate-pop border border-rule bg-brand px-4 py-2.5 font-mono text-xs font-bold text-white uppercase"
                    >
                        {notice}
                    </p>
                )}
            </div>
        </>
    );
}

const KONAMI = [
    'ArrowUp',
    'ArrowUp',
    'ArrowDown',
    'ArrowDown',
    'ArrowLeft',
    'ArrowRight',
    'ArrowLeft',
    'ArrowRight',
    'b',
    'a',
];

function useKonamiCode(onEntered: () => void) {
    useEffect(() => {
        let recent: string[] = [];
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.target instanceof Element && event.target.closest('input, textarea, select')) {
                return;
            }
            const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
            recent = [...recent, key].slice(-KONAMI.length);
            if (recent.join() === KONAMI.join()) {
                recent = [];
                onEntered();
            }
        };
        window.addEventListener('keydown', onKeyDown);

        return () => window.removeEventListener('keydown', onKeyDown);
    }, [onEntered]);
}

/** The footer switch for the playful effects. It reads Off, and can't be pressed, while the device asks for less motion. */
export function WhimsyToggle({ className = '' }: { className?: string }) {
    const on = useWhimsical();
    const motionReduced = useMotionReduced();

    return (
        <button
            type="button"
            onClick={() => setWhimsy(!on)}
            disabled={motionReduced}
            aria-pressed={on}
            title={motionReduced ? 'Off while your device is set to reduce motion' : undefined}
            className={`flex cursor-pointer items-center gap-2 font-mono transition-colors hover:bg-brand-tint hover:text-accent focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent disabled:cursor-not-allowed disabled:text-ink-subtle ${className}`}
        >
            <span aria-hidden="true" className={`size-2.5 border border-current ${on ? 'bg-current' : ''}`} />
            Whimsy
        </button>
    );
}

const HOLD_MS = 350;
// Pixels a second, and how much faster every second the logo is held.
const REWIND_SPEED = 600;
const REWIND_ACCELERATION = 5_200;

/** Handlers for the logo: a press goes home as ever, and holding it winds the page back to the top like a tape. */
export function useHoldToRewind() {
    const release = useRef<(() => void) | null>(null);
    const held = useRef(false);

    useEffect(() => () => release.current?.(), []);

    function onPointerDown(event: PointerEvent) {
        if (event.button !== 0 || !whimsical()) {
            return;
        }
        release.current?.();
        held.current = false;

        let frame = 0;
        const wind = () => {
            held.current = true;
            setTracking(true);
            announce('◀◀ Rew', 60_000);
            const started = performance.now();
            let last = started;
            const step = (now: number) => {
                const speed = REWIND_SPEED + (REWIND_ACCELERATION * (now - started)) / 1000;
                window.scrollBy({ top: (-speed * (now - last)) / 1000, behavior: 'instant' });
                last = now;
                frame = requestAnimationFrame(step);
            };
            frame = requestAnimationFrame(step);
        };
        const timer = setTimeout(wind, HOLD_MS);

        const stop = () => {
            clearTimeout(timer);
            cancelAnimationFrame(frame);
            ENDINGS.forEach((type) => window.removeEventListener(type, stop));
            release.current = null;
            if (held.current) {
                setTracking(false);
                announce(null);
                // The click that ends the hold comes straight after this; any later one is a real press.
                setTimeout(() => (held.current = false), 50);
            }
        };
        ENDINGS.forEach((type) => window.addEventListener(type, stop));
        release.current = stop;
    }

    return {
        draggable: false,
        onPointerDown,
        onClick: (event: MouseEvent) => {
            if (held.current) {
                event.preventDefault();
            }
        },
        // A long press on a phone would open the link's menu over the rewind.
        onContextMenu: (event: MouseEvent) => {
            if (release.current) {
                event.preventDefault();
            }
        },
    };
}

const ENDINGS = ['pointerup', 'pointercancel', 'blur'] as const;

/** The gap between the round numbers worth a party, for a library of this size. */
function milestoneStep(total: number): number {
    return total < 1_000 ? 100 : total < 10_000 ? 1_000 : total < 100_000 ? 5_000 : 10_000;
}

/** The round number passed on the way from `before` to `after` plays, if there was one. */
export function milestoneBetween(before: number, after: number): number | null {
    const step = milestoneStep(after);
    const milestone = Math.floor(after / step) * step;

    return milestone > before && milestone > 0 ? milestone : null;
}

/** Throws confetti when `username`'s lifetime total has passed a round number since this browser last saw it. */
export function useMilestones(username: string, total: number) {
    useEffect(() => {
        const key = `plays-seen:${username}`;
        let before: number;
        try {
            // A first visit has nothing to compare with, so it only takes note.
            before = Number(localStorage.getItem(key) ?? total);
            localStorage.setItem(key, String(Math.max(before, total)));
        } catch {
            return;
        }

        const milestone = milestoneBetween(before, total);
        if (milestone === null || !whimsical()) {
            return;
        }
        // Not cleared on the next refresh of the page's numbers: the milestone has already been written down.
        setTimeout(() => {
            confetti();
            announce(`★ ${milestone.toLocaleString()} scrobbles`, 6_000);
        }, 500);
    }, [username, total]);
}
