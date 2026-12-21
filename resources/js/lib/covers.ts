import { bayerThreshold } from './dither';

// What the pixel field knows about the dithered covers on the page: which canvas is which cover, the colours the
// cursor's tail borrows from it, and the flashlight that rubs it clear.

export interface Cover {
    /** The dithered picture as it was before anything was rubbed away. */
    source: HTMLCanvasElement;
    /** Missing on covers that never show their original in place. */
    flashlight?: Flashlight;
}

const covers = new WeakMap<Element, Cover>();
const palettes = new WeakMap<HTMLCanvasElement, number[]>();

/** Tells the pixel field that `canvas` shows a cover, until the returned function is called. */
export function registerCover(canvas: HTMLCanvasElement, cover: Cover): () => void {
    covers.set(canvas, cover);

    return () => {
        covers.delete(canvas);
        cover.flashlight?.stop();
    };
}

/** The cover drawn at a point in the window, and its canvas, unless something is lying on top of it. */
export function coverAt(x: number, y: number): { canvas: Element; cover: Cover } | null {
    for (const element of document.elementsFromPoint(x, y)) {
        if (element.matches('header, [role=dialog], [data-veil]')) {
            return null;
        }
        const cover = covers.get(element);
        if (cover) {
            return { canvas: element, cover };
        }
    }

    return null;
}

export function pack(red: number, green: number, blue: number): number {
    return ((255 << 24) | (blue << 16) | (green << 8) | red) >>> 0;
}

/** Up to five colours that make a cover recognisable: common ones, leaning towards the vivid. */
export function coverPalette(source: HTMLCanvasElement): number[] {
    const known = palettes.get(source);
    if (known) {
        return known;
    }

    const data = source.getContext('2d')?.getImageData(0, 0, source.width, source.height).data ?? [];
    const scores = new Map<number, number>();
    for (let index = 0; index < data.length; index += 4) {
        const [red, green, blue] = [data[index], data[index + 1], data[index + 2]];
        const vividness = (Math.max(red, green, blue) - Math.min(red, green, blue)) / 255;
        const colour = pack(red, green, blue);
        scores.set(colour, (scores.get(colour) ?? 0) + 0.05 + vividness);
    }
    const palette = [...scores]
        .sort((a, b) => b[1] - a[1])
        .slice(0, 5)
        .map(([colour]) => colour);
    palettes.set(source, palette);

    return palette;
}

// How far the lamp reaches, as a share of the cover, and how long the dither takes to grow back behind it.
const LAMP_RADIUS = 0.3;
const REGROW_SECONDS = 1.1;

export interface Flashlight {
    /** Points the lamp at a spot on the cover, both ways from 0 to 1. */
    shine: (u: number, v: number) => void;
    /** Takes the lamp away and lets the dither grow back. */
    dim: () => void;
    stop: () => void;
}

/** Clears the dither around the cursor, cell by cell, so the original underneath shows where it has been. */
export function createFlashlight(canvas: HTMLCanvasElement, source: HTMLCanvasElement): Flashlight {
    const size = source.width;
    const cleared = new Float32Array(size * size);
    let original: Uint32Array | null = null;
    let lamp: { x: number; y: number } | null = null;
    let frame = 0;
    let last = 0;

    const draw = (now: number) => {
        const context = canvas.getContext('2d');
        original ??= new Uint32Array(source.getContext('2d')!.getImageData(0, 0, size, size).data.buffer);
        if (!context) {
            return;
        }

        const regrown = Math.min(50, now - last) / 1000 / REGROW_SECONDS;
        last = now;
        const image = context.createImageData(size, size);
        const pixels = new Uint32Array(image.data.buffer);
        const radius = size * LAMP_RADIUS;
        let busy = lamp !== null;

        for (let y = 0; y < size; y++) {
            for (let x = 0; x < size; x++) {
                const index = y * size + x;
                let clear = Math.max(0, cleared[index] - regrown);
                if (lamp) {
                    // Past 1 near the middle, so the spot under the cursor is wholly clear, not just mostly.
                    const light = 1.7 * (1 - Math.hypot(x - lamp.x, y - lamp.y) / radius);
                    clear = Math.max(clear, Math.min(1, light));
                }
                cleared[index] = clear;
                busy ||= clear > 0;
                if (bayerThreshold(x, y) >= clear) {
                    pixels[index] = original[index];
                }
            }
        }
        context.putImageData(image, 0, 0);
        frame = busy ? requestAnimationFrame(draw) : 0;
    };

    return {
        shine(u, v) {
            lamp = { x: u * size, y: v * size };
            if (!frame) {
                last = performance.now();
                frame = requestAnimationFrame(draw);
            }
        },
        dim() {
            lamp = null;
        },
        stop() {
            cancelAnimationFrame(frame);
            frame = 0;
            lamp = null;
        },
    };
}
