import { TagLink } from '../components/Controls';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen flex-col items-center justify-center gap-4 bg-paper px-6 text-ink">
            <main className="flex items-stretch border border-rule bg-paper">
                <span className="flex items-center border-r border-rule bg-brand px-5 py-4 font-mono text-lg font-medium text-white">
                    {error.status}
                </span>
                <p className="flex items-center px-5 py-4 text-sm text-ink">{error.message}</p>
            </main>
            <TagLink href="/">
                <span aria-hidden="true">←</span> Rewind home
            </TagLink>
        </div>
    );
}
