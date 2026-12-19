import Link from 'next/link';
import type { FC } from 'react';
import { PiGithubLogo } from 'react-icons/pi';
import ThemeToggle from '@/components/molecules/ThemeToggle';

export interface NavLink {
  label: string;
  href: string;
}

interface NavbarProps {
  name: string;
  logoSrc?: string;
  links: NavLink[];
  githubUrl: string;
}

const NAV_LINK =
  'text-base-content/60 hover:text-accent px-3 py-2 text-sm font-semibold transition-colors';

const NavItemLink: FC<{ link: NavLink; className?: string }> = ({
  link,
  className,
}) =>
  link.href.startsWith('/') ? (
    <Link href={link.href} className={className}>
      {link.label}
    </Link>
  ) : (
    <a href={link.href} className={className}>
      {link.label}
    </a>
  );

const Navbar: FC<NavbarProps> = ({ name, logoSrc, links, githubUrl }) => (
  <header className="border-base-content/10 bg-base-100/90 sticky top-0 z-50 border-b backdrop-blur">
    <div className="mx-auto flex h-16 w-full max-w-6xl items-center gap-2 px-5">
      <Link href="/" className="flex items-center gap-2.5">
        {logoSrc && (
          // eslint-disable-next-line @next/next/no-img-element -- static SVG asset
          <img
            src={logoSrc}
            alt=""
            width={32}
            height={32}
            className="h-8 w-8"
          />
        )}
        <span className="text-lg font-bold tracking-tight">{name}</span>
      </Link>
      <nav className="ml-auto hidden items-center gap-1 md:flex">
        {links.map((link) => (
          <NavItemLink key={link.href} link={link} className={NAV_LINK} />
        ))}
        <ThemeToggle className="btn btn-ghost btn-sm btn-square ml-1" />
        <a
          href={githubUrl}
          target="_blank"
          rel="noopener noreferrer"
          className="btn btn-primary btn-sm ml-2 gap-1.5">
          <PiGithubLogo className="h-4 w-4" />
          GitHub
        </a>
      </nav>
      <div className="ml-auto flex items-center gap-1 md:hidden">
        <ThemeToggle className="btn btn-ghost btn-sm btn-square" />
        <a
          href={githubUrl}
          target="_blank"
          rel="noopener noreferrer"
          aria-label="GitHub repository"
          className="btn btn-ghost btn-sm btn-square">
          <PiGithubLogo className="h-4 w-4" />
        </a>
      </div>
    </div>
    <nav
      aria-label="Mobile"
      className="border-base-content/10 flex gap-1 overflow-x-auto border-t px-3 py-2 md:hidden">
      {links.map((link) => (
        <NavItemLink
          key={link.href}
          link={link}
          className={`${NAV_LINK} whitespace-nowrap`}
        />
      ))}
    </nav>
  </header>
);

export default Navbar;
