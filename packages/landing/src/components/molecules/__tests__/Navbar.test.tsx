import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import Navbar from '../Navbar';

const PROPS = {
  name: 'X',
  logoSrc: '/logo.svg',
  githubUrl: 'https://github.com/a/b',
  links: [
    { label: 'Docs', href: '/docs' },
    { label: 'Downloads', href: '/downloads' },
  ],
};

describe('Navbar', () => {
  it('renders the brand, links, and GitHub link', () => {
    render(<Navbar {...PROPS} />);
    expect(screen.getByText('X')).toBeTruthy();
    expect(screen.getAllByText('Docs').length).toBeGreaterThan(0);
    expect(screen.getAllByText('Downloads').length).toBeGreaterThan(0);
    expect(document.querySelector('img')).toBeTruthy();
    const gh = document.querySelector('a[href="https://github.com/a/b"]');
    expect(gh).toBeTruthy();
  });
});
