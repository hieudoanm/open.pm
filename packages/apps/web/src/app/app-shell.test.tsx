import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

vi.mock('@/components/AuthGate', () => ({
  default: () => <div>auth gate shell</div>,
}));

import RootLayout, { metadata } from './layout';
import Page from './page';

describe('app shell', () => {
  it('defines product metadata and icons', () => {
    expect(metadata.title).toBe('OpenPM');
    expect(metadata.icons).toBeTruthy();
  });

  it('renders the root layout around children', () => {
    render(
      <RootLayout>
        <div>inner content</div>
      </RootLayout>
    );
    expect(screen.getByText('inner content')).toBeTruthy();
    expect(document.documentElement.lang).toBe('en');
    expect(document.documentElement.dataset.theme).toBe('openpm-light');
  });

  it('renders the auth gate on the index page', () => {
    render(<Page />);
    expect(screen.getByText('auth gate shell')).toBeTruthy();
  });
});
