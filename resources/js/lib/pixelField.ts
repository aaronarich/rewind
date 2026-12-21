import { coverAt, coverPalette, pack } from './covers';
import type { Cover } from './covers';
import { bayerThreshold } from './dither';

// One see-through canvas over the whole window that every loose pixel in the app is drawn on: the cursor's tail,
// click ripples, scrobble puffs, confetti, tape noise and the theme wipe. Its cells never move. Things pass over
// them and they switch on and off in Bayer order, which is what makes it read as dither and not as particles.
// Nothing runs while nothing is alight.

export const CELL = 4;

const TAIL_SECONDS = 0.55;
// Below 1, so text under the cursor stays readable through the gaps.
const TAIL_PEAK = 0.62;
const BORROW_MS = 2_500;
const RIPPLE_MS = 420;
const RIPPLE_CELLS = 13;
const WIPE_MS = 420;

interface Particle {
    x: number;
    y: number;
    vx: number;
    vy: number;
    gravity: number;
    /** Seconds; starts below zero for a particle that is still waiting its turn. */
    age: number;
    life: number;
    size: number;
    colour: number;
}

interface Wipe {
    x: number;
    y: number;
    colour: number;
    started: number;
    /** Changes the page while it is hidden; null once that has happened. */
    whenCovered: (() => void) | null;
}

let canvas: HTMLCanvasElement | null = null;
let context: CanvasRenderingContext2D | null = null;
let image: ImageData;
let pixels: Uint32Array;
let columns = 0;
let rows = 0;

let heat = new Float32Array(0);
let tint = new Uint32Array(0);
// The part of the field that has any heat in it; empty when `left > right`.
let warm = { left: 1, right: 0, top: 1, bottom: 0 };

let particles: Particle[] = [];
let ripples: { x: number; y: number; started: number }[] = [];
let wipe: Wipe | null = null;
let trackingSince: number | null = null;

let frame = 0;
let last = 0;
let accent = 0;
let ink = 0;
let paper = 0;

let cursor: { x: number; y: number } | null = null;
let cursorMoved = false;
let lit: { canvas: Element; cover: Cover } | null = null;
let borrowed: number[] = [];
let borrowedUntil = 0;

function themeColour(name: string): number {
    if (!context) {
        return 0;
    }
    // A canvas hands any CSS colour back as #rrggbb.
    context.fillStyle = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    const value = parseInt(String(context.fillStyle).slice(1), 16);

    return pack((value >> 16) & 255, (value >> 8) & 255, value & 255);
}

function readTheme() {
    accent = themeColour('--color-accent');
    ink = themeColour('--color-ink');
    paper = themeColour('--color-paper');
}

function resize() {
    if (!canvas || !context) {
        return;
    }
    columns = Math.ceil(window.innerWidth / CELL);
    rows = Math.ceil(window.innerHeight / CELL);
    canvas.width = columns;
    canvas.height = rows;
    canvas.style.width = `${columns * CELL}px`;
    canvas.style.height = `${rows * CELL}px`;
    image = context.createImageData(columns, rows);
    pixels = new Uint32Array(image.data.buffer);
    heat = new Float32Array(columns * rows);
    tint = new Uint32Array(columns * rows);
    warm = { left: columns, right: -1, top: rows, bottom: -1 };
}

function wake() {
    if (!canvas || frame) {
        return;
    }
    readTheme();
    last = performance.now();
    frame = requestAnimationFrame(draw);
}

/** A steady pseudo-random number from 0 to 1 for a cell, so its colour doesn't flicker between frames. */
function cellNoise(x: number, y: number): number {
    const mixed = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;

    return mixed - Math.floor(mixed);
}

/** The tail's colour in a cell: a cover's colours while over it, thinning back out to cobalt afterwards. */
function tailColour(x: number, y: number, now: number): number {
    const strength = lit ? 1 : (borrowedUntil - now) / BORROW_MS;
    const noise = cellNoise(x, y);
    if (borrowed.length === 0 || noise >= strength) {
        return accent;
    }

    return borrowed[Math.floor(cellNoise(y, x) * borrowed.length)];
}

function warmCell(x: number, y: number, amount: number, colour: number) {
    if (x < 0 || y < 0 || x >= columns || y >= rows || amount <= 0) {
        return;
    }
    const index = y * columns + x;
    if (amount > heat[index]) {
        heat[index] = amount;
        tint[index] = colour;
    }
    warm.left = Math.min(warm.left, x);
    warm.right = Math.max(warm.right, x);
    warm.top = Math.min(warm.top, y);
    warm.bottom = Math.max(warm.bottom, y);
}

/** Warms the cells between two points in the window; a faster cursor leaves a fatter tail. */
function trail(from: { x: number; y: number }, to: { x: number; y: number }) {
    const now = performance.now();
    const distance = Math.hypot(to.x - from.x, to.y - from.y) / CELL;
    const radius = 1.8 + Math.min(2.4, distance / 6);
    const reach = Math.ceil(radius);
    const steps = Math.max(1, Math.ceil(distance));

    for (let step = 0; step <= steps; step++) {
        const centreX = (from.x + ((to.x - from.x) * step) / steps) / CELL;
        const centreY = (from.y + ((to.y - from.y) * step) / steps) / CELL;
        for (let y = Math.floor(centreY) - reach; y <= centreY + reach; y++) {
            for (let x = Math.floor(centreX) - reach; x <= centreX + reach; x++) {
                const away = Math.hypot(x + 0.5 - centreX, y + 0.5 - centreY) / radius;
                if (away < 1) {
                    warmCell(x, y, TAIL_PEAK * (1.2 - away), tailColour(x, y, now));
                }
            }
        }
    }
}

/** Rings are drawn straight into the frame: left to cool like the tail, they would fill in behind themselves. */
function drawRipples(now: number) {
    ripples = ripples.filter((ripple) => now - ripple.started < RIPPLE_MS);
    for (const ripple of ripples) {
        const progress = (now - ripple.started) / RIPPLE_MS;
        const edge = Math.round(progress * RIPPLE_CELLS);
        for (let y = ripple.y - edge; y <= ripple.y + edge; y++) {
            for (let x = ripple.x - edge; x <= ripple.x + edge; x++) {
                // The larger of the two distances makes the ring square, like everything else here.
                const away = Math.max(Math.abs(x - ripple.x), Math.abs(y - ripple.y));
                const inside = x >= 0 && y >= 0 && x < columns && y < rows;
                if (inside && away > edge - 3 && bayerThreshold(x, y) < 1.1 * (1 - progress)) {
                    pixels[y * columns + x] = accent;
                }
            }
        }
    }
}

function drawHeat(elapsed: number) {
    const { left, right, top, bottom } = warm;
    warm = { left: columns, right: -1, top: rows, bottom: -1 };
    for (let y = top; y <= bottom; y++) {
        for (let x = left; x <= right; x++) {
            const index = y * columns + x;
            if (heat[index] <= 0) {
                continue;
            }
            if (bayerThreshold(x, y) < heat[index]) {
                pixels[index] = tint[index];
            }
            heat[index] = Math.max(0, heat[index] - elapsed / TAIL_SECONDS);
            if (heat[index] > 0) {
                warm.left = Math.min(warm.left, x);
                warm.right = Math.max(warm.right, x);
                warm.top = Math.min(warm.top, y);
                warm.bottom = Math.max(warm.bottom, y);
            }
        }
    }
}

function drawParticles(elapsed: number) {
    particles = particles.filter((particle) => particle.age < particle.life && particle.y < rows);
    for (const particle of particles) {
        particle.age += elapsed;
        if (particle.age < 0) {
            continue;
        }
        particle.vy += particle.gravity * elapsed;
        particle.x += particle.vx * elapsed;
        particle.y += particle.vy * elapsed;

        // Whole for the first half of its life, then dithered away.
        const strength = 2 * (1 - particle.age / particle.life);
        for (let dy = 0; dy < particle.size; dy++) {
            for (let dx = 0; dx < particle.size; dx++) {
                const x = Math.floor(particle.x) + dx;
                const y = Math.floor(particle.y) + dy;
                if (x >= 0 && y >= 0 && x < columns && y < rows && bayerThreshold(x, y) < strength) {
                    pixels[y * columns + x] = particle.colour;
                }
            }
        }
    }
}

/** Worn tape: bands of static rolling up the picture, with a little snow in between. */
function drawTracking(now: number, since: number) {
    const bands = 3;
    const height = 6;
    const travelled = ((now - since) / 1000) * rows * 0.9;
    const colours = [ink, paper, accent];

    for (let band = 0; band < bands; band++) {
        const span = rows + height;
        const top = rows - Math.floor((travelled + (band * span) / bands) % span);
        for (let y = Math.max(0, top); y < Math.min(rows, top + height); y++) {
            for (let x = 0; x < columns; x++) {
                if (Math.random() < 0.6) {
                    // Runs of three cells look like torn scan lines; single ones only like noise.
                    pixels[y * columns + x] = colours[Math.floor(cellNoise(Math.floor(x / 3), y + now) * 3)];
                }
            }
        }
    }
    for (let flake = 0; flake < columns * rows * 0.004; flake++) {
        pixels[Math.floor(Math.random() * pixels.length)] = colours[flake % 3];
    }
}

function drawWipe(now: number, current: Wipe) {
    const farthest = Math.hypot(Math.max(current.x, columns - current.x), Math.max(current.y, rows - current.y));
    const band = farthest * 0.45;
    const covering = current.whenCovered !== null;
    const progress = Math.min(1, (now - current.started) / WIPE_MS);
    const front = progress * (farthest + band);

    for (let y = 0; y < rows; y++) {
        for (let x = 0; x < columns; x++) {
            const reached = (front - Math.hypot(x - current.x, y - current.y)) / band > bayerThreshold(x, y);
            if (reached === covering) {
                pixels[y * columns + x] = current.colour;
            }
        }
    }

    if (progress < 1) {
        return;
    }
    if (current.whenCovered) {
        current.whenCovered();
        current.whenCovered = null;
        current.started = now;
        readTheme();
    } else {
        wipe = null;
    }
}

function draw(now: number) {
    frame = 0;
    if (!context) {
        return;
    }
    const elapsed = Math.max(0, Math.min(50, now - last)) / 1000;
    last = now;

    if (cursorMoved) {
        cursorMoved = false;
        lightCover(now);
    }
    pixels.fill(0);
    drawHeat(elapsed);
    drawRipples(now);
    drawParticles(elapsed);
    if (trackingSince !== null) {
        drawTracking(now, trackingSince);
    }
    if (wipe) {
        drawWipe(now, wipe);
    }
    context.putImageData(image, 0, 0);

    const alive =
        warm.right >= 0 || ripples.length > 0 || particles.length > 0 || trackingSince !== null || wipe !== null;
    if ((alive || cursorMoved) && !frame) {
        frame = requestAnimationFrame(draw);
    }
}

/** Finds the cover under the cursor, points its flashlight there and takes its colours for the tail. */
function lightCover(now: number) {
    const found = cursor ? coverAt(cursor.x, cursor.y) : null;
    if (lit && lit.canvas !== found?.canvas) {
        lit.cover.flashlight?.dim();
        borrowedUntil = now + BORROW_MS;
    }
    if (found && cursor) {
        if (lit?.canvas !== found.canvas) {
            borrowed = coverPalette(found.cover.source);
        }
        const box = found.canvas.getBoundingClientRect();
        found.cover.flashlight?.shine((cursor.x - box.left) / box.width, (cursor.y - box.top) / box.height);
    }
    lit = found;
}

// Only a mouse has a cursor for these to follow; a finger would cover them up.
function onPointerMove(event: PointerEvent) {
    if (event.pointerType !== 'mouse') {
        return;
    }
    const next = { x: event.clientX, y: event.clientY };
    wake();
    // No tail while a button is down: someone is selecting text or dragging.
    if (cursor && event.buttons === 0) {
        trail(cursor, next);
    }
    cursor = next;
    cursorMoved = true;
}

function onPointerDown(event: PointerEvent) {
    if (event.pointerType !== 'mouse' || event.button !== 0) {
        return;
    }
    wake();
    ripples.push({
        x: Math.floor(event.clientX / CELL),
        y: Math.floor(event.clientY / CELL),
        started: performance.now(),
    });
}

function onPointerOut(event: PointerEvent) {
    // Leaving the window: whatever comes back in elsewhere shouldn't be joined up with where it left.
    if (event.relatedTarget === null && event.pointerType === 'mouse') {
        wake();
        cursor = null;
        cursorMoved = true;
    }
}

function onScroll() {
    if (cursor) {
        wake();
        cursorMoved = true;
    }
}

/** Draws the field on `target` until the returned function is called. */
export function attachPixelField(target: HTMLCanvasElement): () => void {
    canvas = target;
    context = target.getContext('2d');
    resize();
    window.addEventListener('resize', resize);
    window.addEventListener('pointermove', onPointerMove, { passive: true });
    window.addEventListener('pointerdown', onPointerDown, { passive: true });
    document.addEventListener('pointerout', onPointerOut, { passive: true });
    window.addEventListener('scroll', onScroll, { passive: true });

    return () => {
        window.removeEventListener('resize', resize);
        window.removeEventListener('pointermove', onPointerMove);
        window.removeEventListener('pointerdown', onPointerDown);
        document.removeEventListener('pointerout', onPointerOut);
        window.removeEventListener('scroll', onScroll);
        cancelAnimationFrame(frame);
        finishWipe();
        lit?.cover.flashlight?.dim();
        frame = 0;
        canvas = null;
        context = null;
        cursor = null;
        lit = null;
        borrowed = [];
        particles = [];
        ripples = [];
        trackingSince = null;
    };
}

/** Rolls tape noise over the page until it is called again with `false`. */
export function setTracking(on: boolean) {
    trackingSince = on && canvas ? performance.now() : null;
    wake();
}

/** Jumps a theme wipe that is still spreading to its end, so the page is never left waiting for it. */
export function finishWipe() {
    wipe?.whenCovered?.();
    wipe = null;
}

/**
 * Floods the window with `colour` (`[r, g, b]`) from a point, calls `whenCovered`, then drains the same way.
 * Returns false without calling it when there is no field to draw on.
 */
export function floodFrom(x: number, y: number, colour: [number, number, number], whenCovered: () => void): boolean {
    if (!canvas) {
        return false;
    }
    wipe = { x: x / CELL, y: y / CELL, colour: pack(...colour), started: performance.now(), whenCovered };
    wake();

    return true;
}

function between(low: number, high: number): number {
    return low + Math.random() * (high - low);
}

/** Kicks up a little dust along the bottom edge of something that has just landed. */
export function puff(box: DOMRect) {
    if (!canvas) {
        return;
    }
    wake();
    for (let index = 0; index < 44; index++) {
        const along = Math.random();
        particles.push({
            x: (box.left + along * box.width) / CELL,
            y: box.bottom / CELL - 1,
            vx: (along - 0.5) * 40 + between(-6, 6),
            vy: between(-34, -8),
            gravity: 70,
            age: 0,
            life: between(0.3, 0.75),
            size: 1,
            colour: Math.random() < 0.75 ? accent : ink,
        });
    }
}

/** Throws pixels out in every direction from a point in the window. */
export function burst(x: number, y: number) {
    if (!canvas) {
        return;
    }
    wake();
    for (let index = 0; index < 90; index++) {
        const angle = Math.random() * Math.PI * 2;
        const speed = between(20, 90);
        particles.push({
            x: x / CELL,
            y: y / CELL,
            vx: Math.cos(angle) * speed,
            vy: Math.sin(angle) * speed,
            gravity: 60,
            age: 0,
            life: between(0.6, 1.3),
            size: Math.random() < 0.4 ? 2 : 1,
            colour: Math.random() < 0.8 ? accent : ink,
        });
    }
}

/** Square cobalt confetti over the whole window. */
export function confetti() {
    if (!canvas) {
        return;
    }
    wake();
    const brand = themeColour('--color-brand');
    const colours = [brand, brand, accent, ink];
    for (let index = 0; index < 260; index++) {
        particles.push({
            x: Math.random() * columns,
            y: -4,
            vx: between(-9, 9),
            vy: between(18, 50),
            gravity: 22,
            age: -between(0, 1.6),
            life: between(3, 4.5),
            size: Math.random() < 0.6 ? 2 : 3,
            colour: colours[index % colours.length],
        });
    }
}
