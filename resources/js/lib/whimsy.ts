import { useSyncExternalStore } from 'react';

// The playful layer (cursor tail, flashlight covers, screensaver and friends) hangs off one switch in the footer.
// It is on by default, remembered per browser, and always off while the device asks for less motion.

const STORAGE_KEY = 'whimsy';

const listeners = new Set<() => void>();
const lessMotion = typeof window === 'undefined' ? null : window.matchMedia('(prefers-reduced-motion: reduce)');
let wanted: boolean | null = null;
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

function isWanted(): boolean {
    if (wanted === null) {
        try {
            wanted = localStorage.getItem(STORAGE_KEY) !== 'off';
        } catch {
            wanted = true;
        }
    }

    return wanted;
}

function motionReduced(): boolean {
    return lessMotion?.matches ?? true;
}

/** Whether playful effects should run right now. */
export function whimsical(): boolean {
    return typeof window !== 'undefined' && isWanted() && !motionReduced();
}

export function setWhimsy(on: boolean) {
    wanted = on;
    if (!on) {
        gameBoy = false;
        notice = null;
    }
    try {
        localStorage.setItem(STORAGE_KEY, on ? 'on' : 'off');
    } catch {
        // Private browsing can refuse storage; the choice still holds for this visit.
    }
    changed();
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

export function useMotionReduced(): boolean {
    return useSyncExternalStore(subscribe, motionReduced, never);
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
