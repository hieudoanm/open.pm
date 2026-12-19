import type { NextConfig } from 'next';

const NODE_ENV = process.env.NODE_ENV ?? 'development';

const nextConfig: NextConfig = {
  allowedDevOrigins: ['127.0.0.1', 'localhost'],
  turbopack: {
    rules: {
      '*.css': {
        loaders: ['@tailwindcss/turbopack'],
      },
    },
  },
  output: 'export',
  trailingSlash: true,
  // GitHub Pages project site lives under /open.pm/
  basePath: NODE_ENV === 'production' ? '/open.pm' : '',
  assetPrefix: NODE_ENV === 'production' ? '/open.pm' : '',
  images: { unoptimized: true },
};

export default nextConfig;
