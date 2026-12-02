interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen items-center justify-center bg-white px-6 text-black">
            <main className="shadow-brand-hard flex items-center gap-4 rounded-2xl border-2 border-black bg-white px-6 py-5">
                <span className="border-r-2 border-black pr-4 font-mono text-2xl font-bold text-brand">
                    {error.status}
                </span>
                <p className="text-sm font-medium text-black">{error.message}</p>
            </main>
        </div>
    );
}
