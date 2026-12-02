import type { ReactNode } from 'react';

export default function SectionBand({
    label,
    children,
    last = false,
}: {
    label: string;
    children: ReactNode;
    last?: boolean;
}) {
    return (
        <section className={`flex flex-col md:flex-row ${last ? '' : 'border-b border-black'}`}>
            <div className="flex shrink-0 items-center border-b border-black px-4 py-2.5 md:w-11 md:justify-center md:border-r md:border-b-0 md:px-0 md:py-6">
                <span className="md:vertical-label text-xs font-medium tracking-wide text-black">{label}</span>
            </div>
            <div className="min-w-0 grow">{children}</div>
        </section>
    );
}
