import type { Metadata } from 'next';
import './globals.css';

export const metadata: Metadata = {
  title: 'OpenPM',
  description:
    'Open-source, self-hosted project and product management software',
  icons: {
    icon: [
      { url: '/icon.svg', type: 'image/svg+xml' },
      { url: '/favicon.ico' },
    ],
    apple: '/apple-touch-icon.png',
  },
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en" data-theme="openpm-light" suppressHydrationWarning>
      <body>{children}</body>
    </html>
  );
}
