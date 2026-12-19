import type { Metadata } from 'next';
import { Inter } from 'next/font/google';
import type { FC, ReactNode } from 'react';
import Footer from '@/components/molecules/Footer';
import Navbar from '@/components/molecules/Navbar';
import './globals.css';

const THEME_INIT_SCRIPT = `(function(){try{var t=localStorage.getItem('openpm-landing-theme');if(!t){t=window.matchMedia('(prefers-color-scheme: dark)').matches?'openpm-dark':'openpm-light';}document.documentElement.setAttribute('data-theme',t);}catch(e){}})();`;

const inter = Inter({ subsets: ['latin'] });

const GITHUB = 'https://github.com/hieudoanm/open.pm';
const SITE_URL = 'https://hieudoanm.github.io/open.pm/';
const LOGO =
  process.env.NODE_ENV === 'production' ? '/open.pm/logo.svg' : '/logo.svg';
const NAV_LINKS = [
  { label: 'Features', href: '/#features' },
  { label: 'Workflow', href: '/#workflow' },
  { label: 'Quickstart', href: '/#quickstart' },
  { label: 'Docs', href: '/docs/' },
];

export const metadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: {
    default: 'OpenPM — Self-hosted project management',
    template: '%s — OpenPM',
  },
  description:
    'Open-source project and product management with projects, kanban boards, sprints, roadmaps, workload planning, comments and audit history — backed by one Rust binary and SQLite.',
  keywords: [
    'project management',
    'product management',
    'open source Jira alternative',
    'self-hosted project management',
    'kanban',
    'roadmap',
    'SQLite',
    'Rust',
  ],
  authors: [{ name: 'hieudoanm', url: GITHUB }],
  category: 'software',
  openGraph: {
    siteName: 'OpenPM',
    type: 'website',
    title: 'OpenPM — Self-hosted project management',
    description:
      'Projects, boards, sprints, roadmaps and workload planning in one open-source, self-hosted Rust application.',
    url: SITE_URL,
    images: [`${SITE_URL}og.png`],
  },
  twitter: { card: 'summary_large_image', images: [`${SITE_URL}og.png`] },
};

const JSON_LD = {
  '@context': 'https://schema.org',
  '@type': 'SoftwareApplication',
  name: 'OpenPM',
  applicationCategory: 'BusinessApplication',
  operatingSystem: 'Linux, macOS, Windows',
  description:
    'Open-source, self-hosted project and product management software backed by Rust and SQLite.',
  url: SITE_URL,
  codeRepository: GITHUB,
  license: 'https://opensource.org/licenses/MIT',
  offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
};

interface RootLayoutProps {
  children: ReactNode;
}

const RootLayout: FC<RootLayoutProps> = ({ children }) => (
  <html
    lang="en"
    data-theme="openpm-light"
    suppressHydrationWarning
    className={`scroll-smooth antialiased motion-reduce:scroll-auto ${inter.className}`}>
    <body className="bg-base-100 text-base-content m-0 leading-relaxed">
      <script dangerouslySetInnerHTML={{ __html: THEME_INIT_SCRIPT }} />
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(JSON_LD) }}
      />
      <Navbar
        name="OpenPM"
        logoSrc={LOGO}
        links={NAV_LINKS}
        githubUrl={GITHUB}
      />
      {children}
      <Footer
        name="open.pm"
        tagline="Self-hosted project management · Rust · SQLite · MIT"
        githubUrl={GITHUB}
      />
    </body>
  </html>
);

export default RootLayout;
