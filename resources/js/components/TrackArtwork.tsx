export default function TrackArtwork({
    src,
    alt,
    size = 'sm',
    accent = false,
}: {
    src: string | null;
    alt: string;
    size?: 'sm' | 'lg';
    accent?: boolean;
}) {
    const dims = size === 'lg' ? 'size-20' : 'size-10';

    if (src) {
        return <img src={src} alt={alt} className={`${dims} shrink-0 border border-black object-cover`} />;
    }

    return (
        <div
            aria-hidden="true"
            className={`${dims} flex shrink-0 items-center justify-center border border-black ${
                accent ? 'bg-brand text-white' : 'bg-white text-black'
            }`}
        >
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.5"
                className={size === 'lg' ? 'size-8' : 'size-4'}
            >
                <rect x="4" y="4" width="16" height="16" />
                <circle cx="12" cy="12" r="4.5" />
                <circle cx="12" cy="12" r="1" fill="currentColor" />
            </svg>
        </div>
    );
}
