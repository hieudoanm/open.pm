import Link from 'next/link';
import type { FC } from 'react';

export interface DocsTemplateProps {
  doc: {
    slug: string;
    title: string;
    html: string;
    toc: Array<{ id: string; text: string; level: number }>;
  };
  pages: ReadonlyArray<{ slug: string; title: string }>;
}

const docHref = (slug: string): string => (slug ? `/docs/${slug}/` : '/docs/');

const linkClass = (active: boolean): string =>
  `block rounded-lg px-3 py-2 text-sm no-underline transition-colors ${
    active
      ? 'bg-accent/10 text-accent font-semibold'
      : 'text-base-content/60 hover:bg-base-200 hover:text-base-content'
  }`;

const DocsTemplate: FC<DocsTemplateProps> = ({ doc, pages }) => {
  const currentIndex = pages.findIndex((page) => page.slug === doc.slug);
  const previous = currentIndex > 0 ? pages[currentIndex - 1] : undefined;
  const next =
    currentIndex >= 0 && currentIndex < pages.length - 1
      ? pages[currentIndex + 1]
      : undefined;

  return (
    <main className="mx-auto w-full max-w-6xl px-5 py-10">
      <div className="mb-8 lg:hidden">
        <nav className="flex flex-wrap gap-2" aria-label="Documentation">
          {pages.map((page) => (
            <Link
              key={page.slug || 'index'}
              href={docHref(page.slug)}
              className={`btn btn-sm ${page.slug === doc.slug ? 'btn-primary' : 'btn-ghost'}`}>
              {page.title}
            </Link>
          ))}
        </nav>
      </div>

      <div className="grid grid-cols-1 gap-10 lg:grid-cols-[15rem_minmax(0,1fr)]">
        <aside className="hidden self-start lg:sticky lg:top-24 lg:block">
          <Link
            href="/docs/"
            className="text-base-content mb-3 block text-sm font-bold no-underline">
            Documentation
          </Link>
          <nav aria-label="Documentation" className="space-y-1">
            {pages.map((page) => (
              <Link
                key={page.slug || 'index'}
                href={docHref(page.slug)}
                className={linkClass(page.slug === doc.slug)}>
                {page.title}
              </Link>
            ))}
          </nav>
        </aside>

        <article className="min-w-0">
          <div className="grid grid-cols-1 gap-8 xl:grid-cols-[minmax(0,1fr)_11rem]">
            <div
              className="prose max-w-none"
              dangerouslySetInnerHTML={{ __html: doc.html }}
            />
            {doc.toc.length > 0 && (
              <nav
                aria-label="On this page"
                className="self-start xl:sticky xl:top-24 xl:order-2">
                <p className="text-base-content/50 text-xs font-semibold tracking-wider uppercase">
                  On this page
                </p>
                <ul className="mt-3 space-y-1">
                  {doc.toc.map((heading) => (
                    <li
                      key={heading.id}
                      className={heading.level > 2 ? 'pl-4' : ''}>
                      <a
                        href={`#${heading.id}`}
                        className="text-base-content/60 hover:text-accent block py-0.5 text-sm transition-colors">
                        {heading.text}
                      </a>
                    </li>
                  ))}
                </ul>
              </nav>
            )}
          </div>

          <nav className="border-base-content/10 mt-12 flex items-center justify-between gap-4 border-t pt-6">
            <div className="flex-1">
              {previous && (
                <Link
                  href={docHref(previous.slug)}
                  className="border-base-content/10 hover:border-accent/40 flex max-w-xs items-center gap-3 rounded-xl border px-4 py-3 text-sm no-underline transition-colors">
                  <span aria-hidden="true">←</span>
                  <span className="flex min-w-0 flex-col">
                    <span className="text-base-content/50 text-xs">
                      Previous
                    </span>
                    <span className="truncate font-medium">
                      {previous.title}
                    </span>
                  </span>
                </Link>
              )}
            </div>
            <div className="flex flex-1 justify-end">
              {next && (
                <Link
                  href={docHref(next.slug)}
                  className="border-base-content/10 hover:border-accent/40 flex max-w-xs items-center gap-3 rounded-xl border px-4 py-3 text-sm no-underline transition-colors">
                  <span className="flex min-w-0 flex-col items-end">
                    <span className="text-base-content/50 text-xs">Next</span>
                    <span className="truncate font-medium">{next.title}</span>
                  </span>
                  <span aria-hidden="true">→</span>
                </Link>
              )}
            </div>
          </nav>
        </article>
      </div>
    </main>
  );
};

export default DocsTemplate;
