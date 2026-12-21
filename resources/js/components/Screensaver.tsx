import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { thumbnailSrc } from '../lib/dither';
import { CELL, burst } from '../lib/pixelField';
import { useWhimsical } from '../lib/whimsy';
import DitheredImage from './DitheredImage';

const IDLE_MS = 2 * 60_000;
// A desk that gets bumped shouldn't wake it, only a hand on the mouse.
const WAKE_DISTANCE = 10;
const LOGOS = 3;

/** After two minutes with nobody at the page, `covers` bounce around it the way DVD players used to pass the time. */
export default function Screensaver({ covers, caption }: { covers: string[]; caption: string | null }) {
    const playful = useWhimsical();

    return playful && covers.length > 0 ? <Watcher covers={covers} caption={caption} /> : null;
}

function Watcher({ covers, caption }: { covers: string[]; caption: string | null }) {
    const [asleep, setAsleep] = useState(false);

    useEffect(() => {
        if (asleep) {
            return;
        }
        let timer: ReturnType<typeof setTimeout>;
        const restart = () => {
            clearTimeout(timer);
            // Nobody is watching a hidden tab; the wait starts over when it is shown.
            if (document.visibilityState === 'visible') {
                timer = setTimeout(() => setAsleep(true), IDLE_MS);
            }
        };
        const signs = ['pointermove', 'pointerdown', 'keydown', 'wheel', 'scroll', 'touchmove'] as const;
        signs.forEach((type) => window.addEventListener(type, restart, { passive: true }));
        document.addEventListener('visibilitychange', restart);
        restart();

        return () => {
            clearTimeout(timer);
            signs.forEach((type) => window.removeEventListener(type, restart));
            document.removeEventListener('visibilitychange', restart);
        };
    }, [asleep]);

    return asleep
        ? createPortal(<Bouncing covers={covers} caption={caption} onWake={() => setAsleep(false)} />, document.body)
        : null;
}

function Bouncing({ covers, caption, onWake }: { covers: string[]; caption: string | null; onWake: () => void }) {
    const logos = Math.min(LOGOS, covers.length);
    const logoRefs = useRef<(HTMLDivElement | null)[]>([]);
    // Which cover each logo is wearing. Hitting a wall changes it, where the DVD logo would change colour.
    const [worn, setWorn] = useState(() => Array.from({ length: logos }, (_, index) => index));
    const wake = useRef(onWake);

    useEffect(() => {
        wake.current = onWake;
    });

    useEffect(() => {
        let from: { x: number; y: number } | null = null;
        const onMove = (event: PointerEvent) => {
            from ??= { x: event.clientX, y: event.clientY };
            if (Math.hypot(event.clientX - from.x, event.clientY - from.y) > WAKE_DISTANCE) {
                wake.current();
            }
        };
        const onKey = (event: KeyboardEvent) => {
            // The key that wakes it is spent on that, not on whatever button had the focus.
            event.preventDefault();
            event.stopPropagation();
            wake.current();
        };
        const onOther = () => wake.current();
        window.addEventListener('pointermove', onMove, { passive: true });
        window.addEventListener('keydown', onKey, { capture: true });
        window.addEventListener('wheel', onOther, { passive: true });

        return () => {
            window.removeEventListener('pointermove', onMove);
            window.removeEventListener('keydown', onKey, { capture: true });
            window.removeEventListener('wheel', onOther);
        };
    }, []);

    useEffect(() => {
        const bodies = Array.from({ length: logos }, (_, index) => ({
            x: Math.random() * window.innerWidth * 0.6,
            y: Math.random() * window.innerHeight * 0.6,
            vx: (110 + index * 22) * (Math.random() < 0.5 ? -1 : 1),
            vy: (84 + index * 17) * (Math.random() < 0.5 ? -1 : 1),
        }));
        let frame = 0;
        let last = performance.now();

        const step = (now: number) => {
            const elapsed = Math.min(50, now - last) / 1000;
            last = now;
            bodies.forEach((body, index) => {
                const logo = logoRefs.current[index];
                if (!logo) {
                    return;
                }
                const right = Math.max(0, window.innerWidth - logo.offsetWidth);
                const bottom = Math.max(0, window.innerHeight - logo.offsetHeight);
                body.x += body.vx * elapsed;
                body.y += body.vy * elapsed;

                const hitSide = body.x <= 0 || body.x >= right;
                const hitEnd = body.y <= 0 || body.y >= bottom;
                if (hitSide) {
                    body.vx = Math.abs(body.vx) * (body.x <= 0 ? 1 : -1);
                    body.x = Math.max(0, Math.min(right, body.x));
                }
                if (hitEnd) {
                    body.vy = Math.abs(body.vy) * (body.y <= 0 ? 1 : -1);
                    body.y = Math.max(0, Math.min(bottom, body.y));
                }
                if (hitSide || hitEnd) {
                    setWorn((current) =>
                        current.map((cover, other) => (other === index ? (cover + logos) % covers.length : cover)),
                    );
                    const nearSide = Math.min(body.x, right - body.x);
                    const nearEnd = Math.min(body.y, bottom - body.y);
                    // The moment everyone in the room was waiting for.
                    if (nearSide < CELL * 2 && nearEnd < CELL * 2) {
                        burst(body.x < right / 2 ? 0 : window.innerWidth, body.y < bottom / 2 ? 0 : window.innerHeight);
                    }
                }
                // Moves a cell at a time, so its pixels stay on the same grid as every other effect.
                logo.style.transform = `translate(${Math.round(body.x / CELL) * CELL}px, ${Math.round(body.y / CELL) * CELL}px)`;
            });
            frame = requestAnimationFrame(step);
        };
        frame = requestAnimationFrame(step);

        return () => cancelAnimationFrame(frame);
    }, [logos, covers.length]);

    return (
        <div
            data-veil
            aria-hidden="true"
            onClick={onWake}
            className="fixed inset-0 z-30 animate-fade cursor-none overflow-hidden bg-paper"
        >
            {worn.map((cover, index) => (
                <div
                    // Which logo this is, not which cover it wears.
                    // eslint-disable-next-line react/no-array-index-key
                    key={index}
                    ref={(element) => {
                        logoRefs.current[index] = element;
                    }}
                    className="absolute top-0 left-0"
                >
                    <DitheredImage
                        src={thumbnailSrc(covers[cover % covers.length])}
                        alt=""
                        pixels={40}
                        reveal={false}
                        className="size-28 sm:size-40"
                    />
                </div>
            ))}
            {caption && (
                <p className="absolute bottom-5 left-5 max-w-[80vw] truncate font-mono text-xs text-ink-muted">
                    ▶ {caption}
                </p>
            )}
        </div>
    );
}
