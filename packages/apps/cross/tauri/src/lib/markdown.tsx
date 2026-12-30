import type { ReactNode } from 'react';

import type { Member } from './types';

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function inlineMarkdown(text: string, members: Member[], keyBase: string): ReactNode[] {
  // Escape everything first, then re-introduce formatting tags on the escaped
  // source. Raw HTML never survives, so the output is always safe.
  let html = escapeHtml(text);
  html = html.replace(
    /`([^`]+)`/g,
    '<code class="rounded bg-base-300 px-1 py-0.5 text-[0.85em]">$1</code>'
  );
  html = html.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
  html = html.replace(/\*([^*]+)\*/g, '<em>$1</em>');
  html = html.replace(
    /\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g,
    '<a class="link link-primary" target="_blank" rel="noreferrer" href="$2">$1</a>'
  );
  // Mentions survive escaping unchanged because names contain no HTML chars in
  // practice; compare against escaped member names to stay consistent.
  const sorted = [...members].sort((a, b) => b.name.length - a.name.length);
  for (const member of sorted) {
    const needle = `@${escapeHtml(member.name)}`;
    if (html.includes(needle)) {
      html = html.split(needle).join(
        `<mark class="rounded bg-primary/15 px-0.5 font-medium text-primary" data-member="${member.id}">@${escapeHtml(member.name)}</mark>`
      );
    }
  }
  return [
    <span key={keyBase} dangerouslySetInnerHTML={{ __html: html }} />,
  ];
}

export function renderMarkdown(body: string, members: Member[] = []): ReactNode {
  const lines = body.split('\n');
  const blocks: ReactNode[] = [];
  let list: string[] = [];
  let inCode = false;
  let codeLines: string[] = [];

  const flushList = (index: number) => {
    if (!list.length) return;
    blocks.push(
      <ul key={`ul-${index}`} className="list-disc space-y-1 pl-5">
        {list.map((item, itemIndex) => (
          <li key={itemIndex}>{inlineMarkdown(item, members, `li-${index}-${itemIndex}`)}</li>
        ))}
      </ul>
    );
    list = [];
  };

  lines.forEach((rawLine, index) => {
    const line = rawLine.trimEnd();
    if (line.startsWith('```')) {
      if (inCode) {
        blocks.push(
          <pre
            key={`code-${index}`}
            className="overflow-x-auto rounded-box bg-base-300 p-3 text-xs leading-5">
            <code>{codeLines.join('\n')}</code>
          </pre>
        );
        codeLines = [];
        inCode = false;
      } else {
        flushList(index);
        inCode = true;
      }
      return;
    }
    if (inCode) {
      codeLines.push(rawLine);
      return;
    }
    if (!line.trim()) {
      flushList(index);
      return;
    }
    const heading = line.match(/^(#{1,3})\s+(.*)$/);
    if (heading) {
      flushList(index);
      const level = heading[1].length;
      const size = level === 1 ? 'text-base' : level === 2 ? 'text-sm' : 'text-sm';
      blocks.push(
        <p key={`h-${index}`} className={`${size} font-semibold`}>
          {inlineMarkdown(heading[2], members, `h-in-${index}`)}
        </p>
      );
      return;
    }
    if (line.startsWith('- ') || line.startsWith('* ')) {
      list.push(line.slice(2));
      return;
    }
    flushList(index);
    blocks.push(
      <p key={`p-${index}`} className="leading-6">
        {inlineMarkdown(line, members, `p-in-${index}`)}
      </p>
    );
  });
  if (inCode && codeLines.length) {
    blocks.push(
      <pre
        key="code-tail"
        className="overflow-x-auto rounded-box bg-base-300 p-3 text-xs leading-5">
        <code>{codeLines.join('\n')}</code>
      </pre>
    );
  }
  flushList(lines.length);
  return <div className="space-y-2 text-sm">{blocks}</div>;
}
