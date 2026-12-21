import type { ReactNode } from 'react';

export default function SectionBand({
    label,
    children,
    last = false,
    fill,
}: {
    label: string;
    children: ReactNode;
    last?: boolean;
    fill?: boolean;
}) {
    const shouldFill = fill ?? last;

    return (
        <section
            aria-label={label}
            className={`band flex flex-col md:flex-row ${last ? '' : 'border-b border-rule'} ${shouldFill ? 'grow' : ''}`}
        >
            {/* On small screens the gutter would become a strip repeating the heading below it, so the name moves to aria-label. */}
            <div
                aria-hidden="true"
                className="hidden shrink-0 items-center md:flex md:w-11 md:flex-col md:justify-center md:border-r md:border-rule md:py-6"
            >
                <span className="md:vertical-label shrink-0 whitespace-nowrap text-xs leading-none font-medium tracking-wide text-ink">
                    {label}
                </span>
            </div>
            <div className="flex min-w-0 grow flex-col">{children}</div>
        </section>
    );
}
