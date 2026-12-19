import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import type { JSX } from 'react';
import DocsTemplate from '@/components/templates/DocsTemplate';
import { getDocPages, type DocPage } from '@/lib/docs';

export const generateStaticParams = () =>
  getDocPages().map((page) => ({
    slug: page.slug === '' ? [] : page.slug.split('/'),
  }));

const findDoc = (slug: string[]): DocPage | undefined => {
  const key = slug.join('/');
  return getDocPages().find((page) => page.slug === key);
};

interface DocsPageProps {
  params: Promise<{ slug?: string[] }>;
}

export const generateMetadata = async ({
  params,
}: DocsPageProps): Promise<Metadata> => {
  const { slug = [] } = await params;
  const doc = findDoc(slug);
  const canonical = slug.length ? `/docs/${slug.join('/')}/` : '/docs/';
  const description = doc?.text.replace(/\s+/g, ' ').trim().slice(0, 160);
  return {
    title: doc ? doc.title : 'Docs',
    description,
    alternates: { canonical },
  };
};

const DocsPage = async ({ params }: DocsPageProps): Promise<JSX.Element> => {
  const { slug = [] } = await params;
  const pages = getDocPages();
  const doc = findDoc(slug);
  if (!doc) notFound();

  return <DocsTemplate doc={doc} pages={pages} />;
};

export default DocsPage;
