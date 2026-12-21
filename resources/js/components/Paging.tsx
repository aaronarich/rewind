import { useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { prefersReducedMotion } from '../lib/dither';
import { TagButton } from './Controls';

/** A clamped page of an already-loaded list. */
export interface PageWindow {
    page: number;
    pageCount: number;
    start: number;
    end: number;
    total: number;
}

export function pageWindow(total: number, pageSize: number, requestedPage: number): PageWindow {
    const size = Math.max(pageSize, 1);
    const count = Math.max(total, 0);
    const pageCount = Math.max(Math.ceil(count / size), 1);
    const page = Math.min(Math.max(requestedPage, 0), pageCount - 1);

    return {
        page,
        pageCount,
        start: Math.min(page * size, count),
        end: Math.min((page + 1) * size, count),
        total: count,
    };
}

/** `← PREV   11–20 OF 87 / PAGE 2 / 9   NEXT →`, for lists paged here and lists paged by the server alike. */
export function SectionPager({
    pages,
    noun,
    onStep,
    busy = null,
}: {
    pages: PageWindow;
    /** Plural name of what is being paged, for screen readers: `tracks`. */
    noun: string;
    onStep: (step: -1 | 1) => void;
    /** The step a server-paged list is waiting on, if any. */
    busy?: -1 | 1 | null;
}) {
    const range = pages.total === 0 ? '0 of 0' : `${pages.start + 1}–${pages.end} of ${pages.total.toLocaleString()}`;

    return (
        <nav
            aria-label={`Pages of ${noun}`}
            className="mt-auto flex items-center justify-between gap-3 border-t border-rule/15 bg-surface px-5 py-2.5 sm:px-6"
        >
            <TagButton
                aria-label={`Previous ${noun}`}
                disabled={pages.page === 0 || busy !== null}
                busy={busy === -1}
                onClick={() => onStep(-1)}
            >
                <span aria-hidden="true">←</span> Prev
            </TagButton>
            <p aria-live="polite" className="min-w-0 text-center font-mono leading-tight tabular-nums">
                <span className="block truncate text-xs font-bold text-ink uppercase">{range}</span>
                <span className="block text-[10px] text-ink-subtle uppercase">
                    Page {(pages.page + 1).toLocaleString()} / {pages.pageCount.toLocaleString()}
                </span>
            </p>
            <TagButton
                aria-label={`Next ${noun}`}
                disabled={pages.page >= pages.pageCount - 1 || busy !== null}
                busy={busy === 1}
                onClick={() => onStep(1)}
            >
                Next <span aria-hidden="true">→</span>
            </TagButton>
        </nav>
    );
}

// Room for the sticky header (two rows of it on phones) when a section is scrolled back to its top.
const SCROLL_MARGIN = 'scroll-mt-28 sm:scroll-mt-16';

/**
 * Shows `pageSize` items of a list at a time with a pager underneath, like the iOS app's PagedSection.
 *
 * The whole list is already in the page's props, so paging is instant and costs the server nothing; what it
 * saves is the browser fetching and dithering covers nobody scrolled to. The pager only appears when there is
 * more than one page. Pages slide in from the side they come from (they fade with Reduce Motion).
 */
export function PagedSection<Item>({
    items,
    pageSize = 10,
    noun,
    children,
}: {
    items: Item[];
    pageSize?: number;
    noun: string;
    /** Renders one page; `offset` is the index of its first item in the whole list, for ranks. */
    children: (pageItems: Item[], offset: number) => ReactNode;
}) {
    const [page, setPage] = useState(0);
    const [direction, setDirection] = useState<-1 | 0 | 1>(0);
    const sectionRef = useRef<HTMLDivElement>(null);
    const pages = pageWindow(items.length, pageSize, page);

    function step(by: -1 | 1) {
        setDirection(by);
        setPage(pages.page + by);

        // Someone at the pager has scrolled past the top of the list; bring the new page's first row back.
        const section = sectionRef.current;
        if (section && section.getBoundingClientRect().top < 0) {
            section.scrollIntoView({ block: 'start', behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
        }
    }

    const arrival =
        direction === 0
            ? ''
            : `${direction > 0 ? 'animate-page-next' : 'animate-page-prev'} motion-reduce:animate-fade`;

    return (
        <div ref={sectionRef} className={`flex grow flex-col overflow-x-clip ${SCROLL_MARGIN}`}>
            <div key={pages.page} className={`flex grow flex-col ${arrival}`}>
                {children(items.slice(pages.start, pages.end), pages.start)}
            </div>
            {pages.pageCount > 1 && <SectionPager pages={pages} noun={noun} onStep={step} />}
        </div>
    );
}
