import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { marked } from 'marked';

const DOC_CANDIDATES = [
  path.resolve(process.cwd(), 'docs'),
  path.resolve(process.cwd(), '../../docs'),
];
const DOCS_DIR =
  DOC_CANDIDATES.find((candidate) => existsSync(candidate)) ??
  DOC_CANDIDATES[0];
const REPO_BLOB = 'https://github.com/hieudoanm/open.pm/blob/master';
// Must match basePath in next.config.ts. Raw generated HTML links do not
// receive Next.js basePath handling automatically.
const BASE_PATH = process.env.NODE_ENV === 'production' ? '/open.pm' : '';

export interface DocHeading {
  id: string;
  text: string;
  level: number;
}

export interface DocPage {
  slug: string;
  title: string;
  html: string;
  toc: DocHeading[];
  text: string;
}

const walk = (dir: string, prefix: string, out: string[]): void => {
  for (const entry of readdirSync(dir)) {
    const full = path.join(dir, entry);
    if (statSync(full).isDirectory()) {
      walk(full, prefix ? `${prefix}/${entry}` : entry, out);
    } else if (entry.endsWith('.md')) {
      out.push(prefix ? `${prefix}/${entry}` : entry);
    }
  }
};

const stripOrderPrefix = (segment: string): string =>
  segment.replace(/^\d+-/, '');

const slugFor = (file: string): string => {
  if (file === 'README.md') return '';
  return file.replace(/\.md$/, '').split('/').map(stripOrderPrefix).join('/');
};

const titleFor = (markdown: string, file: string): string => {
  const match = markdown.match(/^#\s+(.+)$/m);
  return match ? match[1].trim() : file;
};

const cleanPathSegment = (segment: string): string =>
  stripOrderPrefix(segment.replace(/\.md$/, ''));

const resolveHref = (href: string, fromSlug: string): string => {
  const [filePart, anchor] = href.split('#');
  const fromDir = fromSlug ? fromSlug.split('/').slice(0, -1) : [];
  const targetParts = filePart.split('/');
  const stack = [...fromDir];
  let escaped = false;

  for (const part of targetParts) {
    if (part === '..') {
      if (stack.length === 0) escaped = true;
      else stack.pop();
    } else if (part !== '.' && part !== '') {
      stack.push(part);
    }
  }

  const suffix = anchor ? `#${anchor}` : '';
  if (escaped) {
    const repoPath = targetParts
      .filter((part) => part !== '..' && part !== '.' && part !== '')
      .join('/');
    return `${REPO_BLOB}/${repoPath}${suffix}`;
  }

  const resolved = stack.map(cleanPathSegment).filter(Boolean).join('/');
  const prefix = resolved
    ? `${BASE_PATH}/docs/${resolved}/`
    : `${BASE_PATH}/docs/`;
  return `${prefix}${suffix}`;
};

const rewriteLinks = (html: string, fromSlug: string): string =>
  html.replace(/href="([^"]*?\.md(?:#[^"]*)?)"/g, (_match, href: string) => {
    return `href="${resolveHref(href, fromSlug)}"`;
  });

const slugify = (text: string): string =>
  text
    .toLowerCase()
    .replace(/<[^>]+>/g, '')
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .trim()
    .replace(/[\s_]+/g, '-');

const addHeadingIds = (html: string): string => {
  const used = new Map<string, number>();
  return html.replace(
    /<h([1-6])>([\s\S]*?)<\/h\1>/g,
    (_match, level: string, inner: string) => {
      let id = slugify(inner);
      const count = used.get(id) ?? 0;
      used.set(id, count + 1);
      if (count > 0) id = `${id}-${count}`;
      return `<h${level} id="${id}">${inner}</h${level}>`;
    }
  );
};

const ENTITIES: Record<string, string> = {
  '&amp;': '&',
  '&lt;': '<',
  '&gt;': '>',
  '&quot;': '"',
  '&#39;': "'",
  '&nbsp;': ' ',
};

const toPlainText = (html: string): string =>
  html
    .replace(/<script[\s\S]*?<\/script>/g, ' ')
    .replace(/<style[\s\S]*?<\/style>/g, ' ')
    .replace(/<[^>]+>/g, ' ')
    .replace(
      /&(?:amp|lt|gt|quot|#39|nbsp);/g,
      (entity) => ENTITIES[entity] ?? entity
    )
    .replace(/\s+/g, ' ')
    .trim();

const extractToc = (html: string): DocHeading[] => {
  const toc: DocHeading[] = [];
  for (const match of html.matchAll(
    /<h([1-6]) id="([^"]*)">([\s\S]*?)<\/h\1>/g
  )) {
    const level = Number(match[1]);
    if (level < 2) continue;
    toc.push({
      level,
      id: match[2],
      text: match[3].replace(/<[^>]+>/g, ''),
    });
  }
  return toc;
};

let cachedPages: DocPage[] | undefined;

export const getDocPages = (): DocPage[] => {
  if (cachedPages) return cachedPages;
  const files: string[] = [];
  walk(DOCS_DIR, '', files);
  files.sort((a, b) => {
    if (a === 'README.md') return -1;
    if (b === 'README.md') return 1;
    return a.localeCompare(b);
  });

  cachedPages = files.map((file) => {
    const slug = slugFor(file);
    const markdown = readFileSync(path.join(DOCS_DIR, file), 'utf8');
    const raw = marked.parse(markdown, { async: false }) as string;
    const html = addHeadingIds(rewriteLinks(raw, slug));
    return {
      slug,
      title: titleFor(markdown, file),
      html,
      toc: extractToc(html),
      text: toPlainText(html),
    };
  });
  return cachedPages;
};

export const resetDocPagesForTests = (): void => {
  cachedPages = undefined;
};
