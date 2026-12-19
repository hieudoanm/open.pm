import { describe, expect, it } from 'vitest';
import { getDocPages } from '../docs';

describe('documentation pipeline', () => {
  it('loads the repository documentation with a clean overview slug', () => {
    const pages = getDocPages();
    expect(pages.length).toBeGreaterThanOrEqual(4);
    expect(pages[0]?.slug).toBe('');
    expect(pages.map((page) => page.slug)).toEqual(
      expect.arrayContaining(['architecture', 'api', 'self-hosting'])
    );
  });

  it('renders markdown headings with stable anchors', () => {
    const architecture = getDocPages().find(
      (page) => page.slug === 'architecture'
    );
    expect(architecture).toBeDefined();
    expect(architecture?.html).toContain('id="crate-responsibilities"');
    expect(architecture?.toc.length).toBeGreaterThan(0);
  });

  it('rewrites relative markdown links into documentation routes', () => {
    const overview = getDocPages().find((page) => page.slug === '');
    expect(overview?.html).toContain('href="/docs/architecture/"');
    expect(overview?.html).toContain('href="/docs/api/"');
  });
});
