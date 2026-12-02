export default function BrandMark({ size = 'md' }: { size?: 'sm' | 'md' | 'lg' }) {
    const box = size === 'lg' ? 'size-12 rounded-full' : size === 'sm' ? 'size-7 rounded-full' : 'size-8 rounded-full';
    const icon = size === 'lg' ? 'size-5' : size === 'sm' ? 'size-3.5' : 'size-4';

    return (
        <span
            aria-hidden="true"
            className={`inline-flex shrink-0 items-center justify-center border-2 border-black bg-brand text-white transition-transform group-hover:-rotate-12 ${box}`}
        >
            <svg viewBox="0 0 24 24" fill="currentColor" className={icon}>
                <path d="M11.4 17.5a.9.9 0 0 1-1.45.7L3.1 12.7a.9.9 0 0 1 0-1.4L9.95 5.8a.9.9 0 0 1 1.45.7v11Zm9.5 0a.9.9 0 0 1-1.45.7l-6.85-5.5a.9.9 0 0 1 0-1.4l6.85-5.5a.9.9 0 0 1 1.45.7v11Z" />
            </svg>
        </span>
    );
}
