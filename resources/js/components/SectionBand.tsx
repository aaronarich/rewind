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
            className={`flex flex-col md:flex-row ${last ? '' : 'border-b border-black'} ${shouldFill ? 'grow' : ''}`}
        >
            <div className="flex shrink-0 items-center border-b border-black px-4 py-2.5 md:w-11 md:flex-col md:justify-center md:border-r md:border-b-0 md:px-0 md:py-6">
                <span className="md:vertical-label shrink-0 whitespace-nowrap text-xs leading-none font-medium tracking-wide text-black">
                    {label}
                </span>
            </div>
            <div className="flex min-w-0 grow flex-col">{children}</div>
        </section>
    );
}
