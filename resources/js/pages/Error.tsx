interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen items-center justify-center bg-white px-6 text-black">
            <main className="flex items-stretch border border-black bg-white">
                <span className="flex items-center border-r border-black bg-brand px-5 py-4 font-mono text-lg font-medium text-white">
                    {error.status}
                </span>
                <p className="flex items-center px-5 py-4 text-sm text-black">{error.message}</p>
            </main>
        </div>
    );
}
