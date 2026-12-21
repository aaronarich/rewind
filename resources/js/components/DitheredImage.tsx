import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createFlashlight, registerCover } from '../lib/covers';
import { cachedDither, ditherImage, paintDither, prefersReducedMotion } from '../lib/dither';
import { useGameBoy, useWhimsical } from '../lib/whimsy';

// loading: the picture is on its way and a dither placeholder stands in for it.
// resolving: the dithered picture is fading in over the placeholder.
// dithered: settled. plain: the pixels could not be read, so the picture shows undithered. missing: no picture.
type Phase = 'loading' | 'resolving' | 'dithered' | 'plain' | 'missing';

/**
 * A picture shown through a chunky colour dither that dissolves to the original on hover.
 *
 * `className` sizes the box (it is always cropped square); `pixels` is the dither's resolution across it.
 * Hovering the picture, or any ancestor marked `group`, reveals the original; on touch screens pressing does.
 * Unless motion is reduced, a mouse is a flashlight instead: only the dither around it clears (`lib/covers.ts`).
 * Pass `reveal={false}` to keep it dithered.
 */
export default function DitheredImage(props: {
    src: string;
    alt: string;
    pixels: number;
    className?: string;
    reveal?: boolean;
}) {
    const gameBoy = useGameBoy();

    // A different picture, or palette, starts over from the placeholder instead of showing the last one's pixels.
    return <Dithered key={`${props.pixels}|${gameBoy}|${props.src}`} {...props} />;
}

function Dithered({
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
    const imageRef = useRef<HTMLImageElement>(null);
    const canvasRef = useRef<HTMLCanvasElement>(null);
    // A cover dithered earlier in this visit is painted before the first frame, with no placeholder at all.
    const [warm] = useState(() => cachedDither(src, pixels));
    const [phase, setPhase] = useState<Phase>(warm ? 'dithered' : 'loading');
    // Reading pixels back needs CORS approval for covers served from another origin (Spotify's CDN). One request
    // made that way serves both the picture and its dither; a host that refuses is asked again without it.
    const [cors, setCors] = useState(true);
    const [source, setSource] = useState(warm);
    const whimsical = useWhimsical();

    useLayoutEffect(() => {
        if (warm && canvasRef.current) {
            paintDither(canvasRef.current, warm);
        }
    }, [warm]);

    // Lets the pixel field find this cover under the cursor, to light it up and to borrow its colours.
    useEffect(() => {
        const canvas = canvasRef.current;
        if (!canvas || !source || !whimsical || phase !== 'dithered') {
            return;
        }
        const unregister = registerCover(canvas, {
            source,
            flashlight: reveal ? createFlashlight(canvas, source) : undefined,
        });

        return () => {
            unregister();
            // The lamp may have been on; put back whatever it had cleared.
            canvas.getContext('2d')?.clearRect(0, 0, canvas.width, canvas.height);
            paintDither(canvas, source);
        };
    }, [source, whimsical, phase, reveal]);

    const onLoad = () => {
        const image = imageRef.current;
        const canvas = canvasRef.current;
        if (!image || !canvas || phase !== 'loading') {
            return;
        }
        if (!cors || image.naturalWidth === 0) {
            setPhase(image.naturalWidth === 0 ? 'missing' : 'plain');
            return;
        }
        try {
            const picture = ditherImage(image, src, pixels);
            paintDither(canvas, picture);
            setSource(picture);
            setPhase(prefersReducedMotion() ? 'dithered' : 'resolving');
        } catch {
            setPhase('plain');
        }
    };

    const onError = () => {
        if (cors) {
            setCors(false);
        } else {
            setPhase('missing');
        }
    };

    // A picture already in the browser's cache can finish before React is listening for it.
    useEffect(() => {
        if (imageRef.current?.complete) {
            onLoad();
        }
        // Only on mount: later loads arrive through the element's own events.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    const waiting = phase === 'loading' || phase === 'resolving' || phase === 'missing';

    return (
        <span className={`relative block overflow-hidden ${className}`}>
            {waiting && (
                <span
                    aria-hidden="true"
                    className={`dither-placeholder absolute inset-0 ${phase === 'loading' ? 'dither-pulse' : ''}`}
                />
            )}
            <img
                ref={imageRef}
                src={src}
                alt={alt}
                crossOrigin={cors ? 'anonymous' : undefined}
                loading="lazy"
                decoding="async"
                onLoad={onLoad}
                onError={onError}
                className={`absolute inset-0 size-full object-cover ${waiting ? 'opacity-0' : ''}`}
            />
            <canvas
                ref={canvasRef}
                aria-hidden="true"
                width={pixels}
                height={pixels}
                hidden={phase === 'plain' || phase === 'missing'}
                onAnimationEnd={() => setPhase((current) => (current === 'resolving' ? 'dithered' : current))}
                className={`absolute inset-0 size-full [image-rendering:pixelated] ${
                    phase === 'loading' ? 'opacity-0' : phase === 'resolving' ? 'animate-resolve' : ''
                } ${
                    reveal && phase === 'dithered'
                        ? `transition-opacity duration-200 group-active:opacity-0 active:opacity-0 motion-reduce:transition-none ${
                              whimsical ? '' : 'group-hover:opacity-0 hover:opacity-0'
                          }`
                        : ''
                }`}
            />
        </span>
    );
}
