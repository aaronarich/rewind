import { TagLink } from '../components/Controls';
import LooseTape from '../components/LooseTape';
import { WhimsyLayer } from '../components/Whimsy';
import { useWhimsical } from '../lib/whimsy';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    const playful = useWhimsical();

    return (
        <div className="flex min-h-screen flex-col items-center justify-center gap-4 bg-paper px-6 py-8 text-ink">
            {playful && error.status === 404 && <LooseTape />}
            <main className="flex items-stretch border border-rule bg-paper">
                <span className="flex items-center border-r border-rule bg-brand px-5 py-4 font-mono text-lg font-medium text-white">
                    {error.status}
                </span>
                <p className="flex items-center px-5 py-4 text-sm text-ink">{error.message}</p>
            </main>
            <TagLink href="/">
                <span aria-hidden="true">←</span> Rewind home
            </TagLink>
            <WhimsyLayer />
        </div>
    );
}
