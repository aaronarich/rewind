import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';

// A cassette that has spilled its tape across the 404 page. Holding it down winds the tape back in.

const WIDTH = 96;
const HEIGHT = 86;
const SHELL = { left: 18, top: 5, width: 60, height: 36 };
const REELS = [SHELL.left + 17, SHELL.left + 43];
const REEL_Y = SHELL.top + 21;
const WIND_SECONDS = 2.6;
// What one press winds when it comes from something that can't hold, such as a screen reader.
const NUDGE = 0.25;

const GLYPHS: Record<string, string[]> = {
    '0': ['###', '#.#', '#.#', '#.#', '###'],
    '4': ['#.#', '#.#', '###', '..#', '..#'],
    A: ['###', '#.#', '###', '#.#', '#.#'],
    D: ['##.', '#.#', '#.#', '#.#', '##.'],
    E: ['###', '#..', '##.', '#..', '###'],
    I: ['###', '.#.', '.#.', '.#.', '###'],
    S: ['###', '#..', '###', '..#', '###'],
    ' ': ['...', '...', '...', '...', '...'],
};

/** Every cell the loose tape covers, in order from the cassette to the end of the tape. */
const TAPE = (() => {
    const cells: [number, number][] = [];
    const samples = 2_400;
    for (let index = 0; index <= samples; index++) {
        const along = index / samples;
        const x = 48 + Math.sin(along * 15) * 40 * Math.min(1, along * 3 + 0.15) + Math.sin(along * 52) * 5;
        const y = SHELL.top + SHELL.height + along * 38 + Math.sin(along * 34) * 5 * Math.min(1, along * 6);
        const cell: [number, number] = [Math.round(x), Math.min(HEIGHT - 2, Math.round(y))];
        const last = cells.at(-1);
        if (!last || last[0] !== cell[0] || last[1] !== cell[1]) {
            cells.push(cell);
        }
    }

    return cells;
})();

function drawCassette(context: CanvasRenderingContext2D, wound: number, angle: number, winding: boolean, now: number) {
    const style = getComputedStyle(context.canvas);
    const ink = style.getPropertyValue('--color-ink');
    const paper = style.getPropertyValue('--color-paper');
    const brand = style.getPropertyValue('--color-brand');
    const { left, top, width, height } = SHELL;
    const fill = (colour: string, x: number, y: number, w = 1, h = 1) => {
        context.fillStyle = colour;
        context.fillRect(x, y, w, h);
    };

    context.clearRect(0, 0, WIDTH, HEIGHT);

    // What is still loose, trembling while it is being pulled in.
    const loose = Math.round(TAPE.length * (1 - wound));
    for (let index = 0; index < loose; index++) {
        const [x, y] = TAPE[index];
        fill(ink, x + (winding ? Math.round(Math.sin(now / 45 + index / 9)) : 0), y);
    }

    fill(ink, left, top, width, height);
    fill(brand, left + 1, top + 1, width - 2, height - 2);
    // The label, then the window the reels turn in.
    fill(paper, left + 5, top + 4, width - 10, 7);
    fill(paper, left + 6, REEL_Y - 7, width - 12, 14);
    fill(ink, left + 14, top + height - 4, width - 28, 3);

    const label = wound >= 1 ? 'SIDE A' : '404';
    [...label].forEach((letter, place) => {
        GLYPHS[letter].forEach((row, y) => {
            [...row].forEach((cell, x) => {
                if (cell === '#') {
                    fill(ink, left + 8 + place * 4 + x, top + 5 + y);
                }
            });
        });
    });

    REELS.forEach((centre, reel) => {
        // The left reel fills up with what the tape on the floor gives back.
        const pack = reel === 0 ? 3.5 + wound * 3 : 4.5;
        for (let y = -7; y < 7; y++) {
            for (let x = -8; x <= 8; x++) {
                const away = Math.hypot(x, y + 0.5);
                const spoke = Math.abs(Math.sin((Math.atan2(y + 0.5, x) + angle) * 1.5)) < 0.42;
                if (away <= pack && (away > 3 || (away > 1 && spoke))) {
                    fill(ink, centre + x, REEL_Y + y);
                }
            }
        }
    });
}

export default function LooseTape() {
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const wound = useRef(0);
    const winding = useRef(false);
    const redraw = useRef(() => {});
    const [done, setDone] = useState(false);

    useEffect(() => {
        const context = canvasRef.current?.getContext('2d');
        if (!context) {
            return;
        }
        let frame = 0;
        let last = 0;
        let angle = 0;

        const draw = (now: number) => {
            frame = 0;
            const elapsed = last ? Math.min(50, now - last) / 1000 : 0;
            last = now;
            const pulling = winding.current && wound.current < 1;
            if (pulling) {
                wound.current = Math.min(1, wound.current + elapsed / WIND_SECONDS);
                angle += elapsed * 9;
            }
            if (wound.current >= 1) {
                setDone(true);
            }
            drawCassette(context, wound.current, angle, pulling, now);
            if (pulling) {
                frame = requestAnimationFrame(draw);
            } else {
                last = 0;
            }
        };
        redraw.current = () => {
            frame ||= requestAnimationFrame(draw);
        };
        redraw.current();

        // Letting go anywhere stops it, including outside the button.
        const stop = () => {
            winding.current = false;
        };
        const endings = ['pointerup', 'pointercancel', 'blur'] as const;
        endings.forEach((type) => window.addEventListener(type, stop));

        return () => {
            cancelAnimationFrame(frame);
            endings.forEach((type) => window.removeEventListener(type, stop));
        };
    }, []);

    const start = () => {
        winding.current = true;
        redraw.current();
    };
    const onKey = (event: KeyboardEvent, pressed: boolean) => {
        if (event.key !== ' ' && event.key !== 'Enter') {
            return;
        }
        event.preventDefault();
        if (pressed) {
            start();
        } else {
            winding.current = false;
        }
    };

    return (
        <div className="flex flex-col items-center gap-3">
            <button
                type="button"
                disabled={done}
                aria-label="Wind the tape back in"
                onPointerDown={start}
                onKeyDown={(event) => onKey(event, true)}
                onKeyUp={(event) => onKey(event, false)}
                onBlur={() => (winding.current = false)}
                onClick={(event) => {
                    // A click with no pointer behind it came from assistive technology, which can't hold.
                    if (event.detail === 0) {
                        wound.current = Math.min(1, wound.current + NUDGE);
                        redraw.current();
                    }
                }}
                onContextMenu={(event) => event.preventDefault()}
                className="cursor-grab touch-none select-none [-webkit-touch-callout:none] focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-accent active:cursor-grabbing disabled:cursor-default"
            >
                <canvas
                    ref={canvasRef}
                    width={WIDTH}
                    height={HEIGHT}
                    className={`block w-96 max-w-[82vw] [image-rendering:pixelated] ${done ? 'animate-tape-hop' : ''}`}
                />
            </button>
            <p role="status" className="text-center font-mono text-xs text-ink-muted">
                {done
                    ? 'All wound up. There is still no page here, though.'
                    : 'Hold the cassette to wind the tape back in.'}
            </p>
        </div>
    );
}
