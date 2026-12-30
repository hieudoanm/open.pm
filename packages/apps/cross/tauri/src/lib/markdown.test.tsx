import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { member } from '@/test/fixtures';

import { renderMarkdown } from './markdown';

describe('renderMarkdown', () => {
  it('escapes raw HTML and renders formatting', () => {
    const { container } = render(
      <>{renderMarkdown('**bold** `code` <script>alert(1)</script>', [])}</>
    );
    expect(container.innerHTML).toContain('<strong>bold</strong>');
    expect(container.innerHTML).toContain('<code');
    expect(container.innerHTML).not.toContain('<script>');
    expect(container.innerHTML).toContain('&lt;script&gt;');
  });

  it('renders headings, lists, links and code fences', () => {
    const { container } = render(
      <>
        {renderMarkdown(
          '## Heading\n- one\n- two\n[site](https://example.com)\n```\nconst a = 1;\n```',
          []
        )}
      </>
    );
    expect(screen.getByText('Heading')).toBeTruthy();
    expect(screen.getByText('one')).toBeTruthy();
    const link = container.querySelector('a');
    expect(link?.getAttribute('href')).toBe('https://example.com');
    expect(container.innerHTML).toContain('const a = 1;');
  });

  it('highlights member mentions', () => {
    const { container } = render(
      <>{renderMarkdown(`ping @${member.name} please review`, [member])}</>
    );
    const mark = container.querySelector('mark');
    expect(mark?.textContent).toBe(`@${member.name}`);
  });
});
