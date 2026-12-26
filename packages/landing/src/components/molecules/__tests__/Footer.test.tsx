import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import Footer from '../Footer';

describe('Footer', () => {
  it('renders the name, tagline, and GitHub link', () => {
    render(
      <Footer name="X" tagline="tag" githubUrl="https://github.com/a/b" />
    );
    expect(screen.getByText(/X/).textContent).toContain('X');
    expect(screen.getByText('tag')).toBeTruthy();
    const gh = document.querySelector('a[href="https://github.com/a/b"]');
    expect(gh).toBeTruthy();
  });
});
