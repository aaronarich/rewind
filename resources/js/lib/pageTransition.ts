import { coverPage } from './pixelField';
import { whimsical } from './whimsy';

let shown: string | null = null;

/**
 * What makes a page a different page. A new range, year filter or page of History changes the one already open, so
 * those stay out of it, as do the background refreshes; another artist or album is somewhere new.
 */
function identity(component: string, url: string): string {
    const { pathname, searchParams } = new URL(url, window.location.origin);

    return [component, pathname, searchParams.get('artist'), searchParams.get('name')].join('|');
}

/**
 * Called with every page Inertia is about to show, once it has arrived and before it is swapped in. Holds a move to
 * a different page back until the old one is covered; `WhimsyLayer` uncovers it when the new one has rendered.
 */
export async function coverForPage(component: string, url: string) {
    if (typeof window === 'undefined') {
        return;
    }
    const next = identity(component, url);
    const moving = shown !== null && shown !== next;
    shown = next;

    if (moving && whimsical() && document.visibilityState === 'visible') {
        await coverPage();
    }
}
