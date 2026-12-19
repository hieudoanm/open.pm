import type { MetadataRoute } from 'next';
import { getDocPages } from '@/lib/docs';

export const dynamic = 'force-static';

const SITE_URL = 'https://hieudoanm.github.io/open.pm';

export default function sitemap(): MetadataRoute.Sitemap {
  return [
    {
      url: `${SITE_URL}/`,
      changeFrequency: 'weekly',
      priority: 1,
    },
    ...getDocPages().map((page) => ({
      url: `${SITE_URL}/docs${page.slug ? `/${page.slug}` : ''}/`,
      changeFrequency: 'weekly' as const,
      priority: 0.7,
    })),
  ];
}
