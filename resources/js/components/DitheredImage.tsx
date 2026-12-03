import { useEffect, useRef } from 'react';

// 4x4 ordered-dither thresholds: the regular crosshatch that gives Game Boy Camera photos their texture.
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
// Shades kept per colour channel. The Game Boy had four greys; four per channel keeps the picture in colour.
const SHADES = 4;

function dither(canvas: HTMLCanvasElement, image: HTMLImageElement) {
    const context = canvas.getContext('2d', { willReadFrequently: true });
    if (!context) {
        throw new Error('2d canvas is unavailable');
    }

    const size = canvas.width;
    // Crop to a centred square first, matching object-cover on the picture underneath.
    const side = Math.min(image.naturalWidth, image.naturalHeight);
    context.imageSmoothingQuality = 'high';
    context.drawImage(
        image,
        (image.naturalWidth - side) / 2,
        (image.naturalHeight - side) / 2,
        side,
        side,
        0,
        0,
        size,
        size,
    );

    const frame = context.getImageData(0, 0, size, size);
    const step = 255 / (SHADES - 1);

    for (let y = 0; y < size; y++) {
        for (let x = 0; x < size; x++) {
            const offset = ((BAYER[(y & 3) * 4 + (x & 3)] + 0.5) / 16 - 0.5) * step;
            const index = (y * size + x) * 4;

            for (let channel = 0; channel < 3; channel++) {
                const shade = Math.round((frame.data[index + channel] + offset) / step) * step;
                frame.data[index + channel] = Math.max(0, Math.min(255, shade));
            }
        }
    }

    context.putImageData(frame, 0, 0);
}

/**
 * A picture shown through a chunky colour dither that dissolves to the original on hover.
 *
 * `className` sizes the box (it is always cropped square); `pixels` is the dither's resolution across it.
 * Hovering the picture, or any ancestor marked `group`, reveals the original; on touch screens pressing does.
 * Pass `reveal={false}` to keep it dithered.
 */
export default function DitheredImage({
    src,
    alt,
    pixels,
    className = '',
    reveal = true,
}: {
    src: string;
    alt: string;
    pixels: number;
    className?: string;
    reveal?: boolean;
}) {
    const boxRef = useRef<HTMLSpanElement>(null);
    const canvasRef = useRef<HTMLCanvasElement>(null);

    useEffect(() => {
        const box = boxRef.current;
        const canvas = canvasRef.current;
        if (!box || !canvas) {
            return;
        }

        let cancelled = false;
        canvas.hidden = false;

        // Wait until the picture is near the viewport, so long lists don't fetch and process every cover at once.
        const observer = new IntersectionObserver(
            (entries) => {
                if (!entries.some((entry) => entry.isIntersecting)) {
                    return;
                }
                observer.disconnect();

                const image = new Image();
                // Reading pixels back needs CORS approval for covers served from another origin (Spotify's CDN).
                image.crossOrigin = 'anonymous';
                image.decoding = 'async';
                image.onload = () => {
                    if (cancelled) {
                        return;
                    }
                    try {
                        dither(canvas, image);
                    } catch {
                        canvas.hidden = true;
                    }
                };
                // Without the dither the plain picture underneath simply shows.
                image.onerror = () => {
                    canvas.hidden = true;
                };
                image.src = src;
            },
            { rootMargin: '300px' },
        );
        observer.observe(box);

        return () => {
            cancelled = true;
            observer.disconnect();
        };
    }, [src, pixels]);

    return (
        <span ref={boxRef} className={`relative block overflow-hidden ${className}`}>
            <img
                src={src}
                alt={alt}
                loading="lazy"
                decoding="async"
                className="absolute inset-0 size-full object-cover"
            />
            <canvas
                ref={canvasRef}
                aria-hidden="true"
                width={pixels}
                height={pixels}
                className={`absolute inset-0 size-full bg-surface [image-rendering:pixelated] ${
                    reveal
                        ? 'transition-opacity duration-200 group-hover:opacity-0 group-active:opacity-0 hover:opacity-0 active:opacity-0 motion-reduce:transition-none'
                        : ''
                }`}
            />
        </span>
    );
}
