import { fireEvent, render, screen } from '@testing-library/react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('next/font/google', () => ({
  Inter: () => ({ className: 'inter-test' }),
}));

import DocsPage, {
  generateMetadata,
  generateStaticParams,
} from '@/app/docs/[[...slug]]/page';
import RootLayout, { metadata } from '@/app/layout';
import Loading from '@/app/loading';
import NotFound from '@/app/not-found';
import HomePage from '@/app/page';
import sitemap from '@/app/sitemap';
import CTA from '@/components/molecules/CTA';
import Hero from '@/components/molecules/Hero';
import SectionHead from '@/components/molecules/SectionHead';
import Navbar from '@/components/molecules/Navbar';
import ThemeToggle, {
  DARK_THEME,
  LIGHT_THEME,
  THEME_STORAGE_KEY,
} from '@/components/molecules/ThemeToggle';
import DocsTemplate from '@/components/templates/DocsTemplate';
import { getDocPages } from '@/lib/docs';

describe('landing site rendering', () => {
  it('renders the complete marketing homepage', () => {
    render(<HomePage />);

    expect(screen.getByText(/actually own/)).toBeTruthy();
    expect(
      screen.getByText('The core workflows, without enterprise SaaS gravity')
    ).toBeTruthy();
    expect(
      screen.getByText('From portfolio shape to delivery signal')
    ).toBeTruthy();
    expect(
      screen.getByText('A small system you can inspect, backup and fork')
    ).toBeTruthy();
    expect(
      screen.getByText('Run it before your coffee gets cold')
    ).toBeTruthy();
    expect(
      screen.getByText('Authentication and role-based access')
    ).toBeTruthy();
    expect(screen.getByText('Read the system before you run it')).toBeTruthy();
    expect(screen.getByText('Own the system that plans the work')).toBeTruthy();
    expect(
      document.querySelector('a[href="/docs/architecture"]')
    ).not.toBeNull();
  });

  it('renders the root layout, navigation, footer and theme toggle', () => {
    const html = renderToString(
      <RootLayout>
        <div>Route content</div>
      </RootLayout>
    );

    expect(html).toContain('Route content');
    expect(html).toContain('OpenPM');
    expect(html).toContain('Self-hosted project management');

    render(
      <Navbar
        name="OpenPM"
        logoSrc="/logo.svg"
        links={[{ label: 'Docs', href: '/docs/' }]}
        githubUrl="https://github.com/hieudoanm/open.pm"
      />
    );
    document.documentElement.dataset.theme = LIGHT_THEME;
    fireEvent.click(screen.getAllByLabelText('Toggle dark mode')[0]);
    expect(document.documentElement.dataset.theme).toBe(DARK_THEME);
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe(DARK_THEME);
    fireEvent.click(screen.getAllByLabelText('Toggle dark mode')[0]);
    expect(document.documentElement.dataset.theme).toBe(LIGHT_THEME);
  });

  it('renders not-found and loading routes', () => {
    render(
      <>
        <NotFound />
        <Loading />
      </>
    );
    expect(screen.getByText('Page not found')).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Back to OpenPM' })).toBeTruthy();
    expect(document.querySelector('.loading')).not.toBeNull();
  });

  it('builds metadata and the sitemap from documentation pages', async () => {
    expect(metadata.title).toBeTruthy();
    const pages = getDocPages();
    const urls = sitemap().map((entry) => entry.url);
    expect(urls).toContain('https://hieudoanm.github.io/open.pm/');
    expect(urls.length).toBe(pages.length + 1);

    expect(generateStaticParams()).toContainEqual({ slug: [] });
    expect(generateStaticParams()).toContainEqual({ slug: ['architecture'] });
    await expect(
      generateMetadata({ params: Promise.resolve({ slug: ['architecture'] }) })
    ).resolves.toMatchObject({
      title: expect.any(String),
      alternates: { canonical: '/docs/architecture/' },
    });
    await expect(
      generateMetadata({ params: Promise.resolve({}) })
    ).resolves.toMatchObject({
      title: expect.any(String),
      alternates: { canonical: '/docs/' },
    });
  });

  it('renders the async docs route and documentation navigation', async () => {
    const element = await DocsPage({
      params: Promise.resolve({ slug: ['architecture'] }),
    });
    render(element);

    expect(screen.getAllByText('Architecture').length).toBeGreaterThan(0);
    expect(screen.getByText('On this page')).toBeTruthy();
    expect(screen.getByText('Previous')).toBeTruthy();
    expect(screen.getByText('Next')).toBeTruthy();
  });

  it('covers missing documentation metadata and not-found branches', async () => {
    await expect(
      generateMetadata({ params: Promise.resolve({ slug: ['missing'] }) })
    ).resolves.toMatchObject({
      title: 'Docs',
      description: undefined,
      alternates: { canonical: '/docs/missing/' },
    });

    let error: unknown;
    try {
      await DocsPage({ params: Promise.resolve({ slug: ['missing'] }) });
    } catch (cause) {
      error = cause;
    }
    expect(error).toBeTruthy();
  });

  it('renders external navigation links', () => {
    render(
      <Navbar
        name="OpenPM"
        links={[
          { label: 'Internal', href: '/docs/' },
          { label: 'External', href: 'https://example.com/docs' },
        ]}
        githubUrl="https://github.com/hieudoanm/open.pm"
      />
    );

    expect(screen.getAllByRole('link', { name: 'External' })[0]).toHaveProperty(
      'href',
      'https://example.com/docs'
    );
  });

  it('renders first and last documentation page navigation boundaries', () => {
    const pages = getDocPages();
    const first = pages[0];
    const last = pages[pages.length - 1];
    const { rerender } = render(<DocsTemplate doc={first} pages={pages} />);
    expect(screen.queryByText('Previous')).toBeNull();
    expect(screen.getByText('Next')).toBeTruthy();

    rerender(<DocsTemplate doc={last} pages={pages} />);
    expect(screen.getByText('Previous')).toBeTruthy();
    expect(screen.queryByText('Next')).toBeNull();
  });

  it('renders link variants in hero, CTA and section headings', () => {
    render(
      <>
        <Hero
          title="Hero"
          description="Hero body"
          primary={{
            label: 'External',
            href: 'https://example.com',
            external: true,
          }}
          secondary={{ label: 'Anchor', href: '#section' }}
          stats={[{ value: 1, label: 'stat' }]}>
          <p>Preview</p>
        </Hero>
        <Hero
          title="Internal hero"
          description="Internal body"
          primary={{ label: 'Internal hero action', href: '/docs/' }}
          stats={[]}
        />
        <CTA
          title="CTA"
          description="CTA body"
          primary={{ label: 'Internal', href: '/docs/' }}
          secondary={{ label: 'Hash', href: '#docs' }}
        />
        <SectionHead
          eyebrow="Eyebrow"
          title="Aligned"
          description="Description"
          align="left"
        />
      </>
    );

    expect(screen.getByRole('link', { name: 'External' })).toHaveProperty(
      'target',
      '_blank'
    );
    expect(screen.getByRole('link', { name: 'Anchor' })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Internal' })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Hash' })).toBeTruthy();
    expect(screen.getByText('Preview')).toBeTruthy();
    expect(
      screen.getByRole('link', { name: 'Internal hero action' })
    ).toBeTruthy();
  });

  it('keeps the theme changed when storage is unavailable', () => {
    const setItem = vi
      .spyOn(Storage.prototype, 'setItem')
      .mockImplementation(() => {
        throw new Error('unavailable');
      });
    document.documentElement.dataset.theme = LIGHT_THEME;
    render(<ThemeToggle />);

    fireEvent.click(screen.getByLabelText('Toggle dark mode'));
    expect(document.documentElement.dataset.theme).toBe(DARK_THEME);
    setItem.mockRestore();
  });
});
