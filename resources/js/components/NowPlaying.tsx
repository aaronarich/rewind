import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { bayerThreshold, cachedDither, thumbnailSrc } from '../lib/dither';
import { useWhimsical, whimsical } from '../lib/whimsy';
import type { NowPlayingItem } from '../types/rewind';
import { formatDurationMs } from '../types/rewind';
import { SourceTag } from './Controls';
import { MusicLink, albumHref, artistHref, trackHref } from './MusicLinks';
import TrackArtwork from './TrackArtwork';

/** The Overview band's panel for the track playing right now. */
export default function NowPlaying({ track, username }: { track: NowPlayingItem; username: string }) {
    const playful = useWhimsical();

    return (
        <div className="flex min-w-0 flex-col border-t border-rule bg-paper lg:col-span-4 lg:border-t-0 lg:border-l">
            <div className="flex items-center justify-between border-b border-rule bg-brand px-4 py-2 text-white">
                <div className="flex items-center gap-2">
                    <span aria-hidden="true" className="inline-flex h-3 items-end gap-0.5">
                        <span className="eq-bar-1 h-full w-0.5 bg-white" />
                        <span className="eq-bar-2 h-full w-0.5 bg-white" />
                        <span className="eq-bar-3 h-full w-0.5 bg-white" />
                    </span>
                    <span className="font-mono text-xs font-medium uppercase">Now playing</span>
                </div>
                <SourceTag source={track.source} className="border-white/40! text-white!" />
            </div>
            <div className="flex grow items-center gap-4 p-4">
                <CrumblingCover track={track} username={username} />
                <div className="min-w-0 grow">
                    <p className="truncate text-base font-medium text-ink">
                        <MusicLink href={trackHref(username, track.artist_name, track.track_name)}>
                            {track.track_name}
                        </MusicLink>
                    </p>
                    <p className="mt-0.5 truncate text-sm text-ink-muted">
                        <MusicLink href={artistHref(username, track.artist_name)}>{track.artist_name}</MusicLink>
                    </p>
                    {track.release_name && (
                        <p className="mt-0.5 truncate font-mono text-xs text-ink-subtle">
                            <MusicLink href={albumHref(username, track.artist_name, track.release_name)}>
                                {track.release_name}
                            </MusicLink>
                        </p>
                    )}
                </div>
            </div>
            {track.duration_ms ? (
                playful ? (
                    <Playhead startedAt={track.started_at} durationMs={track.duration_ms} />
                ) : (
                    <div className="flex items-center justify-between border-t border-rule px-4 py-1.5 font-mono text-xs text-ink-muted">
                        <span>Track length</span>
                        <span className="text-ink">{formatDurationMs(track.duration_ms)}</span>
                    </div>
                )
            ) : null}
        </div>
    );
}

// The pixels across a `TrackArtwork size="lg"` cover.
const COVER_PIXELS = 56;
// Spotify is quiet for a few seconds between songs, and the panel goes away with it. A cover that left this
// recently still counts as the one before.
const REMEMBER_MS = 60_000;

let previous: { username: string; track: string; artwork: string | null; at: number } | null = null;

/** The cover of the current track. When the track changes, the old cover falls to bits and the new one is built from them. */
function CrumblingCover({ track, username }: { track: NowPlayingItem; username: string }) {
    const [rubble, setRubble] = useState<{ id: string; cover: HTMLCanvasElement } | null>(null);
    const id = `${track.artist_name}|${track.track_name}`;
    const artwork = track.artwork_url;

    useLayoutEffect(() => {
        const before = previous;
        if (
            whimsical() &&
            before?.artwork &&
            before.username === username &&
            before.track !== id &&
            Date.now() - before.at < REMEMBER_MS
        ) {
            const cover = cachedDither(thumbnailSrc(before.artwork), COVER_PIXELS);
            setRubble(cover && { id, cover });
        }

        const remember = () => {
            previous = { username, track: id, artwork, at: Date.now() };
        };
        remember();

        return remember;
    }, [id, username, artwork]);

    return (
        <div className="relative shrink-0">
            <TrackArtwork
                src={artwork}
                alt={track.release_name ?? track.track_name}
                artist={track.artist_name}
                size="lg"
                accent
            />
            {rubble && (
                <Rubble
                    key={rubble.id}
                    from={rubble.cover}
                    to={artwork && thumbnailSrc(artwork)}
                    onDone={() => setRubble(null)}
                />
            )}
        </div>
    );
}

// Seconds. Each pixel falls, lies in the pile, takes on its new colour there and climbs to its new place.
const FALL = 0.32;
const FALL_SPREAD = 0.4;
const SETTLED = 0.8;
const RISE = 0.4;
const RISE_SPREAD = 0.5;
const GIVE_UP = 5;

function Rubble({ from, to, onDone }: { from: HTMLCanvasElement; to: string | null; onDone: () => void }) {
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const done = useRef(onDone);

    useLayoutEffect(() => {
        const context = canvasRef.current?.getContext('2d');
        const pixelsOf = (picture: HTMLCanvasElement) =>
            new Uint32Array(picture.getContext('2d')!.getImageData(0, 0, COVER_PIXELS, COVER_PIXELS).data.buffer);
        if (!context) {
            return;
        }

        const size = COVER_PIXELS;
        const image = context.createImageData(size, size);
        const output = new Uint32Array(image.data.buffer);
        const before = pixelsOf(from);
        let after: Uint32Array | null = null;

        // Where each pixel comes to rest: a heap, tallest in the middle.
        const restX = new Uint8Array(size * size);
        const restY = new Uint8Array(size * size);
        for (let index = 0; index < size * size; index++) {
            const x = Math.max(0, Math.min(size - 1, (index % size) + Math.round((Math.random() - 0.5) * 18)));
            const height = 17 * (1 - Math.abs(x - size / 2) / (size * 0.62));
            restX[index] = x;
            restY[index] = size - 1 - Math.floor(Math.random() * height);
        }

        let frame = 0;
        let clock = 0;
        let waited = 0;
        let last = performance.now();

        const draw = (now: number) => {
            const elapsed = Math.min(50, now - last) / 1000;
            last = now;
            clock += elapsed;
            if (clock >= SETTLED && !after) {
                // The pile waits for the new cover, which may still be on its way from the server.
                const cover = to ? cachedDither(to, size) : null;
                after = cover && pixelsOf(cover);
                clock = after ? clock : SETTLED;
                waited += elapsed;
                if (!after && (!to || waited > GIVE_UP)) {
                    done.current();
                    return;
                }
            }

            output.fill(0);
            for (let index = 0; index < size * size; index++) {
                const x = index % size;
                const y = Math.floor(index / size);
                const chance = bayerThreshold(x, y);
                const rise = (clock - SETTLED - chance * 0.2 - (1 - y / size) * RISE_SPREAD) / RISE;
                // Lower rows let go first, so the picture comes down from the bottom.
                const fall = (clock - (chance * 0.4 + (1 - y / size) * 0.6) * FALL_SPREAD) / FALL;

                const away = rise > 0 ? (1 - Math.min(1, rise)) ** 3 : Math.min(1, Math.max(0, fall)) ** 2;
                const drawX = Math.round(x + (restX[index] - x) * away);
                const drawY = Math.round(y + (restY[index] - y) * away);
                output[drawY * size + drawX] = after ? after[index] : before[index];
            }
            context.putImageData(image, 0, 0);

            if (clock > SETTLED + 0.2 + RISE_SPREAD + RISE) {
                done.current();
                return;
            }
            frame = requestAnimationFrame(draw);
        };
        draw(last);

        return () => cancelAnimationFrame(frame);
    }, [from, to]);

    return (
        <canvas
            ref={canvasRef}
            aria-hidden="true"
            width={COVER_PIXELS}
            height={COVER_PIXELS}
            className="pointer-events-none absolute inset-0 size-full border border-rule bg-surface [image-rendering:pixelated]"
        />
    );
}

const PLAYHEAD_CELL = 3;
const BAR_ROWS = 4;
// Rows above the bar: the walker's seven and room for it to hop.
const HEADROOM = 11;

// A cassette on legs. Its eyes are the reels.
const BODY = ['.#########.', '##...#...##', '##.#.#.#.##', '##...#...##', '.#########.'];
const BLINK = ['.#########.', '##...#...##', '##...#...##', '##.#.#.#.##', '.#########.'];
const STRIDES = [
    ['..#.....#..', '.##....##..'],
    ['...#...#...', '...##..##..'],
];
const WALKER_WIDTH = BODY[0].length;
const HOP_MS = 420;

/** How far the track has got: a dithered bar with a small cassette walking along the end of it. Point at it and it hops. */
function Playhead({ startedAt, durationMs }: { startedAt: string; durationMs: number }) {
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const elapsedRef = useRef<HTMLSpanElement>(null);
    const hopped = useRef(-Infinity);

    useEffect(() => {
        const canvas = canvasRef.current;
        const context = canvas?.getContext('2d');
        if (!canvas || !context) {
            return;
        }

        const start = new Date(startedAt).getTime();
        let frame = 0;
        let last = -Infinity;

        const draw = (now: number) => {
            frame = requestAnimationFrame(draw);
            // Twelve frames a second suits a creature eleven pixels wide.
            if (now - last < 80) {
                return;
            }
            last = now;

            const columns = Math.floor(canvas.clientWidth / PLAYHEAD_CELL);
            if (columns <= 0) {
                return;
            }
            if (canvas.width !== columns) {
                canvas.width = columns;
            }
            const elapsed = Math.max(0, Math.min(durationMs, Date.now() - start));
            const head = Math.round((elapsed / durationMs) * columns);
            const finished = elapsed >= durationMs;
            if (elapsedRef.current) {
                elapsedRef.current.textContent = elapsed < 1000 ? '0:00' : formatDurationMs(elapsed);
            }

            context.clearRect(0, 0, columns, canvas.height);
            context.fillStyle = getComputedStyle(canvas).color;
            for (let y = 0; y < BAR_ROWS; y++) {
                for (let x = 0; x < columns; x++) {
                    // Solid behind, thinning out over the last stretch, and a sparse path still to walk.
                    const strength = x < head ? Math.min(1, 0.45 + (head - x) / 28) : 0.13;
                    if (bayerThreshold(x, y) < strength) {
                        context.fillRect(x, HEADROOM + y, 1, 1);
                    }
                }
            }

            const air = (now - hopped.current) / HOP_MS;
            const hop = air < 1 ? Math.round(Math.sin(air * Math.PI) * 4) : 0;
            // It has nowhere left to go at the end, so it stands still and waits for the next song.
            const legs = STRIDES[finished || hop > 0 ? 0 : Math.floor(now / 260) % 2];
            const sprite = [...(now % 4_100 < 170 ? BLINK : BODY), ...legs];
            const left = Math.max(0, Math.min(columns - WALKER_WIDTH, head - Math.floor(WALKER_WIDTH / 2)));
            sprite.forEach((row, y) => {
                [...row].forEach((cell, x) => {
                    if (cell === '#') {
                        context.fillRect(left + x, HEADROOM - sprite.length - hop + y, 1, 1);
                    }
                });
            });
        };
        frame = requestAnimationFrame(draw);

        return () => cancelAnimationFrame(frame);
    }, [startedAt, durationMs]);

    return (
        <div className="border-t border-rule px-4 pt-2 pb-1.5">
            <canvas
                ref={canvasRef}
                aria-hidden="true"
                width={1}
                height={HEADROOM + BAR_ROWS}
                onPointerEnter={() => (hopped.current = performance.now())}
                onPointerDown={() => (hopped.current = performance.now())}
                className="block w-full text-accent [image-rendering:pixelated]"
                style={{ height: (HEADROOM + BAR_ROWS) * PLAYHEAD_CELL }}
            />
            <div className="mt-1.5 flex items-center justify-between font-mono text-xs text-ink-muted tabular-nums">
                <span ref={elapsedRef} aria-hidden="true">
                    0:00
                </span>
                <span className="text-ink">
                    <span className="sr-only">Track length </span>
                    {formatDurationMs(durationMs)}
                </span>
            </div>
        </div>
    );
}
