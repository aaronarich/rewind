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
    const dims = size === 'lg' ? 'size-16 rounded-xl' : 'size-10 rounded-lg';

    if (src) {
        return <img src={src} alt={alt} className={`${dims} shrink-0 border-2 border-black object-cover`} />;
    }

    return (
        <div
            aria-hidden="true"
            className={`${dims} flex shrink-0 items-center justify-center border-2 ${
                accent ? 'border-black bg-brand text-white' : 'border-black bg-white text-black'
            }`}
        >
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                className={size === 'lg' ? 'size-7' : 'size-4'}
            >
                <circle cx="12" cy="12" r="8.5" />
                <circle cx="12" cy="12" r="2.25" fill="currentColor" />
            </svg>
        </div>
    );
}
