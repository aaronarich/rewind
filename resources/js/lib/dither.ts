import { isGameBoy } from './whimsy';

// 4x4 ordered-dither thresholds: the regular crosshatch that gives Game Boy Camera photos their texture. The covers,
// the loading mark and the sweep bar are all drawn from this one matrix.
export const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/** The threshold (0 to 1) for a pixel, repeating every four pixels. */
export function bayerThreshold(x: number, y: number): number {
    return (BAYER[(y & 3) * 4 + (x & 3)] + 0.5) / 16;
}

// Shades kept per colour channel. The Game Boy had four greys; four per channel keeps the picture in colour.
const SHADES = 4;
// The Game Boy's own four shades, darkest first, for the mode the Konami code switches on.
const GAME_BOY = [
    [15, 56, 15],
    [48, 98, 48],
    [139, 172, 15],
    [155, 188, 15],
];

// Dithered covers by picture and resolution, most recently used last. Pages share most of their covers, so a
// cover dithered once is drawn straight away everywhere else instead of waiting on the picture again.
const dithered = new Map<string, HTMLCanvasElement>();
// A 112px tile is about 50 kB of pixels and a thumbnail 4 kB, so this tops out at a few megabytes.
const CACHE_LIMIT = 240;

// Both palettes share the cache, so switching between them never shows a cover in the wrong one.
function palettePrefix(): string {
    return isGameBoy() ? 'green' : 'colour';
}

function cacheKey(src: string, pixels: number): string {
    return `${palettePrefix()}-${pixels}|${src}`;
}

/** The dithered `src` from earlier in this visit, if there is one. */
export function cachedDither(src: string, pixels: number): HTMLCanvasElement | null {
    const key = cacheKey(src, pixels);
    const hit = dithered.get(key);
    if (!hit) {
        return null;
    }
    dithered.delete(key);
    dithered.set(key, hit);

    return hit;
}

/** The most detailed dither held for any of `sources`, to stand in for a picture that is still loading. */
export function largestCachedDither(sources: string[]): HTMLCanvasElement | null {
    let best: HTMLCanvasElement | null = null;
    for (const [key, canvas] of dithered) {
        const src = key.slice(key.indexOf('|') + 1);
        if (key.startsWith(palettePrefix()) && sources.includes(src) && (!best || canvas.width > best.width)) {
            best = canvas;
        }
    }

    return best;
}

/** Dithers the centred square of a picture down to `pixels` across. Throws when its pixels can't be read. */
export function ditherSource(source: CanvasImageSource, width: number, height: number, pixels: number) {
    const canvas = document.createElement('canvas');
    canvas.width = pixels;
    canvas.height = pixels;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    if (!context) {
        throw new Error('2d canvas is unavailable');
    }

    // Crop to a centred square first, matching object-cover on the picture underneath.
    const side = Math.min(width, height);
    context.imageSmoothingQuality = 'high';
    context.drawImage(source, (width - side) / 2, (height - side) / 2, side, side, 0, 0, pixels, pixels);

    const frame = context.getImageData(0, 0, pixels, pixels);
    const step = 255 / (SHADES - 1);
    const green = isGameBoy();

    for (let y = 0; y < pixels; y++) {
        for (let x = 0; x < pixels; x++) {
            const offset = (bayerThreshold(x, y) - 0.5) * step;
            const index = (y * pixels + x) * 4;

            if (green) {
                const light = frame.data[index] * 0.299 + frame.data[index + 1] * 0.587 + frame.data[index + 2] * 0.114;
                const shade = Math.max(0, Math.min(SHADES - 1, Math.round((light + offset) / step)));
                frame.data.set(GAME_BOY[shade], index);
                continue;
            }

            for (let channel = 0; channel < 3; channel++) {
                const shade = Math.round((frame.data[index + channel] + offset) / step) * step;
                frame.data[index + channel] = Math.max(0, Math.min(255, shade));
            }
        }
    }

    context.putImageData(frame, 0, 0);

    return canvas;
}

/**
 * Dithers a loaded picture to `pixels` across and remembers the result. Throws when the picture's pixels can't be
 * read, which is what a cross-origin picture served without CORS headers does.
 */
export function ditherImage(image: HTMLImageElement, src: string, pixels: number): HTMLCanvasElement {
    const canvas = ditherSource(image, image.naturalWidth, image.naturalHeight, pixels);

    dithered.set(cacheKey(src, pixels), canvas);
    if (dithered.size > CACHE_LIMIT) {
        dithered.delete(dithered.keys().next().value as string);
    }

    return canvas;
}

/** Copies a dithered picture onto a canvas in the page. */
export function paintDither(target: HTMLCanvasElement, source: HTMLCanvasElement) {
    if (target.width !== source.width || target.height !== source.height) {
        target.width = source.width;
        target.height = source.height;
    }
    target.getContext('2d')?.drawImage(source, 0, 0);
}

// Spotify serves each cover at several sizes behind one id; thumbnails only need the 300px one, not the 640px default.
export function thumbnailSrc(src: string): string {
    return src.replace('i.scdn.co/image/ab67616d0000b273', 'i.scdn.co/image/ab67616d00001e02');
}

export function prefersReducedMotion(): boolean {
    return typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
