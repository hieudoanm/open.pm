import type { FC } from 'react';
import type { IconType } from 'react-icons';
import Reveal from './Reveal';

export interface Feature {
  title: string;
  body: string;
  icon: IconType;
}

interface FeaturesProps {
  title: string;
  description: string;
  features: Feature[];
}

const Features: FC<FeaturesProps> = ({ title, description, features }) => (
  <Reveal duration={0.5}>
    <section id="features" className="py-20">
      <div className="mx-auto w-full max-w-6xl px-5">
        <div className="mx-auto mb-12 max-w-2xl text-center">
          <h2 className="text-base-content m-0 text-3xl leading-tight font-bold tracking-tight text-balance md:text-4xl">
            {title}
          </h2>
          <p className="text-base-content/60 mt-4 text-lg">{description}</p>
        </div>
        <div className="grid grid-cols-1 gap-5 sm:grid-cols-2 lg:grid-cols-3">
          {features.map((feature) => (
            <article
              key={feature.title}
              className="card border-base-300 bg-base-100 border p-6">
              <div className="bg-accent/10 text-accent mb-4 flex h-11 w-11 items-center justify-center rounded-xl">
                <feature.icon className="h-6 w-6" />
              </div>
              <h3 className="text-base-content m-0 mb-2 text-lg leading-tight font-semibold text-balance">
                {feature.title}
              </h3>
              <p className="text-base-content/60 m-0 text-sm leading-relaxed">
                {feature.body}
              </p>
            </article>
          ))}
        </div>
      </div>
    </section>
  </Reveal>
);

export default Features;
