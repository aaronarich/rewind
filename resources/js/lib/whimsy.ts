import { useSyncExternalStore } from 'react';

// The playful layer (cursor tail, flashlight covers, screensaver and friends) is part of how Rewind looks, so it has
// no switch of its own. It stands down only while the device asks for less motion.

const listeners = new Set<() => void>();
const lessMotion = typeof window === 'undefined' ? null : window.matchMedia('(prefers-reduced-motion: reduce)');
let gameBoy = false;
let notice: string | null = null;
let noticeTimer: ReturnType<typeof setTimeout> | undefined;

function changed() {
    listeners.forEach((listener) => listener());
}

lessMotion?.addEventListener('change', changed);

function subscribe(listener: () => void) {
    listeners.add(listener);

    return () => {
        listeners.delete(listener);
    };
}

/** Whether playful effects should run right now. */
export function whimsical(): boolean {
    return lessMotion !== null && !lessMotion.matches;
}

/** Whether covers are being dithered to the Game Boy's four greens. */
export function isGameBoy(): boolean {
    return gameBoy && whimsical();
}

export function toggleGameBoy() {
    gameBoy = !gameBoy;
    announce(gameBoy ? 'Game Boy mode' : 'Back to colour');
    changed();
}

/** Shows a line in the corner of the screen for `duration` ms, or until `announce(null)` when it is omitted. */
export function announce(text: string | null, duration?: number) {
    clearTimeout(noticeTimer);
    notice = text;
    if (text !== null) {
        noticeTimer = setTimeout(() => announce(null), duration ?? 2_500);
    }
    changed();
}

const never = () => false;

export function useWhimsical(): boolean {
    return useSyncExternalStore(subscribe, whimsical, never);
}

export function useGameBoy(): boolean {
    return useSyncExternalStore(subscribe, isGameBoy, never);
}

export function useNotice(): string | null {
    return useSyncExternalStore(
        subscribe,
        () => notice,
        () => null,
    );
}
