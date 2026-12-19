import Link from 'next/link';

export default function NotFound() {
  return (
    <main className="mx-auto flex min-h-[60vh] w-full max-w-6xl flex-col items-center justify-center px-5 py-20 text-center">
      <p className="text-accent text-sm font-bold tracking-[0.2em] uppercase">
        404
      </p>
      <h1 className="mt-3 text-4xl font-bold tracking-tight">Page not found</h1>
      <p className="text-base-content/60 mt-4 max-w-md">
        The page may have moved, or the documentation link may point to a file
        that does not exist yet.
      </p>
      <Link href="/" className="btn btn-primary mt-8">
        Back to OpenPM
      </Link>
    </main>
  );
}
