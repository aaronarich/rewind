export default function BrandMark({ size = 'md' }: { size?: 'sm' | 'md' | 'lg' }) {
    const box = size === 'lg' ? 'size-8' : size === 'sm' ? 'size-5' : 'size-6';
    const icon = size === 'lg' ? 'size-4' : size === 'sm' ? 'size-2.5' : 'size-3';

    return (
        <span
            aria-hidden="true"
            className={`inline-flex shrink-0 items-center justify-center bg-brand text-white ${box}`}
        >
            <svg viewBox="0 0 24 24" fill="currentColor" className={icon}>
                <path d="M11 18 3 12l8-6v12Zm10 0-8-6 8-6v12Z" />
            </svg>
        </span>
    );
}
