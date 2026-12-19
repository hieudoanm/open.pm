'use client';

import type { FC } from 'react';
import { PiMoon, PiSun } from 'react-icons/pi';

export const THEME_STORAGE_KEY = 'openpm-landing-theme';
export const LIGHT_THEME = 'openpm-light';
export const DARK_THEME = 'openpm-dark';

const toggleTheme = () => {
  const root = document.documentElement;
  const next = root.dataset.theme === DARK_THEME ? LIGHT_THEME : DARK_THEME;
  root.setAttribute('data-theme', next);
  try {
    localStorage.setItem(THEME_STORAGE_KEY, next);
  } catch {
    // Storage can be unavailable in private browsing; the session theme still changes.
  }
};

const ThemeToggle: FC<{ className?: string }> = ({ className }) => (
  <button
    type="button"
    onClick={toggleTheme}
    aria-label="Toggle dark mode"
    title="Toggle dark mode"
    className={className ?? 'btn btn-ghost btn-sm btn-square'}>
    <PiMoon className="theme-icon-moon h-4 w-4" />
    <PiSun className="theme-icon-sun h-4 w-4" />
  </button>
);

export default ThemeToggle;
