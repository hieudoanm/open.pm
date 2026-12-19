import type { FC } from 'react';

interface SectionHeadProps {
  eyebrow?: string;
  title: string;
  description?: string;
  align?: 'left' | 'center';
}

const SectionHead: FC<SectionHeadProps> = ({
  eyebrow,
  title,
  description,
  align = 'center',
}) => (
  <div
    className={`${align === 'center' ? 'mx-auto text-center' : ''} max-w-2xl`}>
    {eyebrow && (
      <p className="text-accent mb-3 text-xs font-bold tracking-[0.2em] uppercase">
        {eyebrow}
      </p>
    )}
    <h2 className="text-base-content m-0 text-3xl leading-tight font-bold tracking-tight text-balance md:text-4xl">
      {title}
    </h2>
    {description && (
      <p className="text-base-content/60 mt-4 text-lg leading-relaxed">
        {description}
      </p>
    )}
  </div>
);

export default SectionHead;
