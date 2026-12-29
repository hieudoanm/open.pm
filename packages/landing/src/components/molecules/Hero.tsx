import Link from 'next/link';
import type { FC, ReactNode } from 'react';
import type { CTALink } from './CTA';
import Reveal from './Reveal';

export interface HeroStat {
  value: string | number;
  label: string;
}

interface HeroProps {
  title: ReactNode;
  description: ReactNode;
  primary: CTALink;
  secondary?: CTALink;
  stats: HeroStat[];
  children?: ReactNode;
}

const HeroButton: FC<{ link: CTALink; className: string }> = ({
  link,
  className,
}) =>
  link.external ? (
    <a href={link.href} target="_blank" rel="noreferrer" className={className}>
      {link.label}
    </a>
  ) : link.href.startsWith('#') ? (
    <a href={link.href} className={className}>
      {link.label}
    </a>
  ) : (
    <Link href={link.href} className={className}>
      {link.label}
    </Link>
  );

const Hero: FC<HeroProps> = ({
  title,
  description,
  primary,
  secondary,
  stats,
  children,
}) => (
  <Reveal mode="animate" duration={0.55} y={24}>
    <section className="overflow-hidden pt-20 pb-16 md:pt-24">
      <div className="mx-auto grid w-full max-w-6xl grid-cols-1 items-center gap-12 px-5 lg:grid-cols-[0.92fr_1.08fr]">
        <div className="min-w-0">
          <h1 className="text-base-content m-0 text-4xl leading-[1.05] font-bold tracking-tight text-balance md:text-6xl">
            {title}
          </h1>
          <p className="text-base-content/60 mt-6 max-w-xl text-xl leading-relaxed">
            {description}
          </p>
          <div className="mt-8 flex flex-wrap gap-3">
            <HeroButton link={primary} className="btn btn-primary btn-lg" />
            {secondary && (
              <HeroButton link={secondary} className="btn btn-ghost btn-lg" />
            )}
          </div>
          <dl className="mt-10 grid w-full grid-cols-3 gap-5">
            {stats.map((stat) => (
              <div key={stat.label}>
                <dt className="text-base-content text-2xl font-bold tabular-nums md:text-3xl">
                  {stat.value}
                </dt>
                <dd className="text-base-content/60 m-0 mt-1 text-sm">
                  {stat.label}
                </dd>
              </div>
            ))}
          </dl>
        </div>
        <div className="min-w-0">{children}</div>
      </div>
    </section>
  </Reveal>
);

export default Hero;
