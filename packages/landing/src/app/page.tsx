import Link from 'next/link';
import type { FC } from 'react';
import {
  PiArrowsClockwise,
  PiCalendarBlank,
  PiCheck,
  PiColumns,
  PiDatabase,
  PiFileArrowDown,
  PiFolderOpen,
  PiListChecks,
  PiLockKey,
  PiPulse,
  PiRocketLaunch,
  PiSquaresFour,
  PiTable,
  PiUsers,
  PiX,
} from 'react-icons/pi';
import CTA from '@/components/molecules/CTA';
import Features, { type Feature } from '@/components/molecules/Features';
import Hero from '@/components/molecules/Hero';
import SectionHead from '@/components/molecules/SectionHead';

const GITHUB = 'https://github.com/hieudoanm/open.pm';

const FEATURES: Feature[] = [
  {
    title: 'Portfolio command center',
    body: 'Track project health, ownership, target dates, open estimates, overdue work and completion from one dashboard.',
    icon: PiSquaresFour,
  },
  {
    title: 'Agent software factory',
    body: 'Move work through exactly four columns — backlog, dev, unit/e2e test and release — with atomic agent claims, timed leases, recovery and structured verification evidence.',
    icon: PiColumns,
  },
  {
    title: 'Operational table',
    body: 'Use dense inline editing when a board is too visual: search, triage, assign, estimate and update statuses quickly.',
    icon: PiTable,
  },
  {
    title: 'Sprints and roadmaps',
    body: 'Connect sprint windows, project phases and dated commitments without losing sight of the portfolio timeline.',
    icon: PiCalendarBlank,
  },
  {
    title: 'Capacity awareness',
    body: 'See assigned points and open work by teammate so planning conversations start with visible constraints.',
    icon: PiUsers,
  },
  {
    title: 'Audit-ready activity',
    body: 'Comments, mutation history and JSON export keep decisions visible and the workspace portable.',
    icon: PiPulse,
  },
];

const WORKFLOWS = [
  {
    step: '01',
    title: 'Shape the portfolio',
    body: 'Create projects with keys, leads, colors, dates and status. Archive completed work without deleting its history.',
  },
  {
    step: '02',
    title: 'Break down delivery',
    body: 'Capture epics, stories, bugs and chores with estimates, labels, assignees, reporters, due dates and rich descriptions.',
  },
  {
    step: '03',
    title: 'Run the system',
    body: 'Use the board for flow, the table for triage and the work-item drawer for detail, comments and status movement.',
  },
  {
    step: '04',
    title: 'Inspect and adapt',
    body: 'Review workload, roadmap timing, overdue commitments and activity before the next planning cycle.',
  },
];

interface TerminalLine {
  text: string;
  tone?: 'command' | 'output' | 'comment';
}

interface TerminalProps {
  title: string;
  lines: TerminalLine[];
}

const Terminal: FC<TerminalProps> = ({ title, lines }) => (
  <div className="overflow-hidden rounded-2xl border border-zinc-800 bg-zinc-950 text-zinc-100 shadow-none">
    <div className="flex items-center gap-2 border-b border-white/10 px-4 py-3">
      <span className="h-2.5 w-2.5 rounded-full bg-white/25" />
      <span className="h-2.5 w-2.5 rounded-full bg-white/25" />
      <span className="h-2.5 w-2.5 rounded-full bg-white/25" />
      <span className="ml-2 text-xs font-semibold text-zinc-400">{title}</span>
    </div>
    <div className="overflow-x-auto p-4 font-mono text-sm leading-7">
      {lines.map((line, index) => (
        <div key={`${line.text}-${index}`} className="whitespace-nowrap">
          {line.tone !== 'output' && line.tone !== 'comment' && (
            <span className="mr-2 text-zinc-500 select-none">$</span>
          )}
          <span
            className={
              line.tone === 'output'
                ? 'text-zinc-500'
                : line.tone === 'comment'
                  ? 'text-sky-400'
                  : 'text-zinc-100'
            }>
            {line.text}
          </span>
        </div>
      ))}
    </div>
  </div>
);

const BoardCard: FC<{
  title: string;
  project: string;
  points: string;
  accent: string;
}> = ({ title, project, points, accent }) => (
  <div className="border-base-300 bg-base-100 min-w-0 rounded-xl border p-3 text-left shadow-none">
    <div className="flex items-center justify-between gap-3">
      <span className={`badge badge-sm border-0 text-white ${accent}`}>
        {project}
      </span>
      <span className="text-base-content/40 text-xs tabular-nums">
        {points}
      </span>
    </div>
    <p className="mt-2 mb-0 text-sm leading-snug font-medium">{title}</p>
  </div>
);

const ProductPreview: FC = () => (
  <div className="relative">
    <div className="border-base-300 bg-base-100 overflow-hidden rounded-2xl border shadow-2xl shadow-black/10">
      <div className="border-base-300 flex items-center gap-2 border-b px-4 py-3">
        <span className="bg-error/70 h-2.5 w-2.5 rounded-full" />
        <span className="bg-warning/70 h-2.5 w-2.5 rounded-full" />
        <span className="bg-success/70 h-2.5 w-2.5 rounded-full" />
        <span className="text-base-content/40 ml-3 text-xs">
          localhost:8080
        </span>
      </div>
      <div className="grid sm:min-h-[26rem] sm:grid-cols-[4.5rem_1fr]">
        <aside className="border-base-300 bg-base-200/70 hidden flex-col items-center gap-3 border-r py-4 sm:flex">
          {[
            PiSquaresFour,
            PiFolderOpen,
            PiColumns,
            PiCalendarBlank,
            PiUsers,
          ].map((Icon, index) => (
            <span
              key={index}
              className={`flex h-9 w-9 items-center justify-center rounded-xl ${
                index === 2
                  ? 'bg-accent text-accent-content'
                  : 'text-base-content/40'
              }`}>
              <Icon className="h-4.5 w-4.5" />
            </span>
          ))}
        </aside>
        <div className="bg-base-200/60 min-w-0 p-4">
          <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
            <div>
              <p className="text-base-content/50 mb-1 text-xs font-semibold uppercase">
                Software factory board
              </p>
              <h2 className="m-0 text-lg font-bold">Sprint 12 — Platform</h2>
            </div>
            <span className="btn btn-primary btn-sm">New item</span>
          </div>
          <div className="min-w-0 pb-1">
            <div className="grid min-w-0 gap-3 md:grid-cols-2">
              <section className="bg-base-100/70 min-w-0 rounded-2xl p-3">
                <div className="mb-3 flex items-center justify-between">
                  <h3 className="m-0 text-sm font-semibold">Backlog</h3>
                  <span className="badge badge-neutral badge-sm">2</span>
                </div>
                <div className="space-y-3">
                  <BoardCard
                    title="Create agent-ready implementation brief"
                    project="CORE"
                    points="5 pts"
                    accent="bg-sky-500"
                  />
                  <p className="text-base-content/40 m-0 text-xs">+1 more</p>
                </div>
              </section>
              <section className="bg-base-100/70 min-w-0 rounded-2xl p-3">
                <div className="mb-3 flex items-center justify-between">
                  <h3 className="m-0 text-sm font-semibold">Dev</h3>
                  <span className="badge badge-neutral badge-sm">2</span>
                </div>
                <div className="space-y-3">
                  <BoardCard
                    title="Implement atomic backlog claim"
                    project="APP"
                    points="8 pts"
                    accent="bg-blue-600"
                  />
                  <p className="text-base-content/40 m-0 text-xs">+1 more</p>
                </div>
              </section>
              <section className="bg-base-100/70 min-w-0 rounded-2xl p-3">
                <div className="mb-3 flex items-center justify-between">
                  <h3 className="m-0 text-sm font-semibold">Test</h3>
                  <span className="badge badge-neutral badge-sm">2</span>
                </div>
                <div className="space-y-3">
                  <BoardCard
                    title="Unit-test evidence workflow"
                    project="TEAM"
                    points="2 pts"
                    accent="bg-amber-500"
                  />
                  <p className="text-base-content/40 m-0 text-xs">+1 more</p>
                </div>
              </section>
              <section className="bg-base-100/70 min-w-0 rounded-2xl p-3">
                <div className="mb-3 flex items-center justify-between">
                  <h3 className="m-0 text-sm font-semibold">Release</h3>
                  <span className="badge badge-neutral badge-sm">1</span>
                </div>
                <div className="space-y-3">
                  <BoardCard
                    title="Verified factory walkthrough"
                    project="SF"
                    points="2 pts"
                    accent="bg-emerald-600"
                  />
                </div>
              </section>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
);

const ScopeRow: FC<{ label: string; available: boolean; note?: string }> = ({
  label,
  available,
  note,
}) => (
  <tr>
    <td className="font-medium">{label}</td>
    <td>
      {available ? (
        <span className="text-success inline-flex items-center gap-2">
          <PiCheck className="h-4 w-4" /> Included
        </span>
      ) : (
        <span className="text-error inline-flex items-center gap-2">
          <PiX className="h-4 w-4" /> Not yet
        </span>
      )}
    </td>
    <td className="text-base-content/60">{note}</td>
  </tr>
);

const HomePage: FC = () => (
  <main>
    <Hero
      title={
        <>
          Project management your team can{' '}
          <span className="text-accent">actually own.</span>
        </>
      }
      description="OpenPM is an open-source, self-hosted system for projects, work items, sprints, roadmaps, workload and delivery insight — no per-seat pricing and no external database service."
      primary={{ label: 'View on GitHub', href: GITHUB, external: true }}
      secondary={{ label: 'Run it locally', href: '#quickstart' }}
      stats={[
        { value: '1', label: 'Rust process' },
        { value: '1', label: 'SQLite database' },
        { value: '0', label: 'required services' },
      ]}>
      <ProductPreview />
    </Hero>

    <Features
      title="The core workflows, without enterprise SaaS gravity"
      description="OpenPM focuses on the practical operating system of a product team: clarify the portfolio, execute work, understand capacity and keep the data portable."
      features={FEATURES}
    />

    <section id="workflow" className="bg-base-200 py-20">
      <div className="mx-auto w-full max-w-6xl px-5">
        <SectionHead
          eyebrow="Workflow"
          title="From portfolio shape to delivery signal"
          description="The interface is organized around the way small product teams actually operate rather than around a maze of disconnected modules."
        />
        <div className="mt-12 grid gap-5 md:grid-cols-2 lg:grid-cols-4">
          {WORKFLOWS.map((workflow) => (
            <article
              key={workflow.step}
              className="card border-base-300 bg-base-100 border p-6">
              <span className="text-accent text-sm font-bold tabular-nums">
                {workflow.step}
              </span>
              <h3 className="mt-5 mb-2 text-lg font-semibold">
                {workflow.title}
              </h3>
              <p className="text-base-content/60 m-0 text-sm leading-relaxed">
                {workflow.body}
              </p>
            </article>
          ))}
        </div>
      </div>
    </section>

    <section id="architecture" className="py-20">
      <div className="mx-auto grid w-full max-w-6xl items-start gap-10 px-5 lg:grid-cols-[0.95fr_1.05fr]">
        <div>
          <SectionHead
            align="left"
            eyebrow="Self-host first"
            title="A small system you can inspect, backup and fork"
            description="The production deployment is deliberately boring: a release Rust binary, an exported static UI and one SQLite data directory. That makes OpenPM suitable for home labs, internal platforms and teams that want operational control."
          />
          <div className="mt-8 grid gap-4 sm:grid-cols-2">
            <div className="card border-base-300 border p-5">
              <PiDatabase className="text-accent h-6 w-6" />
              <h3 className="mt-3 mb-1 font-semibold">Embedded durability</h3>
              <p className="text-base-content/60 m-0 text-sm">
                Foreign keys, indexes, idempotent migrations and deterministic
                repository code in Rust.
              </p>
            </div>
            <div className="card border-base-300 border p-5">
              <PiFileArrowDown className="text-accent h-6 w-6" />
              <h3 className="mt-3 mb-1 font-semibold">Portable export</h3>
              <p className="text-base-content/60 m-0 text-sm">
                Export the complete workspace as JSON through the CLI or API
                without stopping the service.
              </p>
            </div>
            <div className="card border-base-300 border p-5">
              <PiArrowsClockwise className="text-accent h-6 w-6" />
              <h3 className="mt-3 mb-1 font-semibold">Upgrade-friendly</h3>
              <p className="text-base-content/60 m-0 text-sm">
                Migrations run at boot, demo seeding is opt-out and the database
                remains the only persistent state.
              </p>
            </div>
            <div className="card border-base-300 border p-5">
              <PiLockKey className="text-accent h-6 w-6" />
              <h3 className="mt-3 mb-1 font-semibold">Private by topology</h3>
              <p className="text-base-content/60 m-0 text-sm">
                Deploy behind your VPN, reverse proxy or identity-aware access
                layer while built-in authentication is on the roadmap.
              </p>
            </div>
          </div>
        </div>
        <div className="card border border-zinc-800 bg-zinc-950 p-6 font-mono text-sm leading-7 text-zinc-100">
          <p className="m-0 mb-4 text-xs tracking-wider text-zinc-500 uppercase">
            Production topology
          </p>
          <pre className="m-0 overflow-x-auto whitespace-pre-wrap">
            {`Browser
  │ same-origin static UI + /api/* JSON
  ▼
pm-server · axum · port 8080
  │ typed repository calls
  ▼
pm-store · rusqlite · connection pool
  │
  ▼
SQLite · $PM_DATA/open-pm.db`}
          </pre>
        </div>
      </div>
    </section>

    <section id="quickstart" className="bg-base-200 py-20">
      <div className="mx-auto w-full max-w-6xl px-5">
        <SectionHead
          eyebrow="Quickstart"
          title="Run it before your coffee gets cold"
          description="Develop with the API and UI side by side, or build once and let the Rust process serve everything on one port."
        />
        <div className="mt-12 grid gap-6 lg:grid-cols-3">
          <Terminal
            title="development"
            lines={[
              { text: 'pnpm install' },
              { text: 'cargo run -p pm -- serve' },
              { text: 'pnpm --filter @open-pm/app dev' },
              { text: '# UI on :3100, API on :8080', tone: 'comment' },
            ]}
          />
          <Terminal
            title="single process"
            lines={[
              { text: 'pnpm build' },
              { text: 'cargo run --release -p pm -- serve' },
              { text: '# then open http://localhost:8080', tone: 'comment' },
              { text: '# static UI and API share one origin', tone: 'comment' },
            ]}
          />
          <Terminal
            title="docker"
            lines={[
              { text: 'docker build -t openpm .' },
              { text: 'docker run -p 8080:8080 \\' },
              { text: '  -v openpm-data:/data openpm' },
              { text: '# SQLite state stays in the volume', tone: 'comment' },
            ]}
          />
        </div>
      </div>
    </section>

    <section id="fit" className="py-20">
      <div className="mx-auto grid w-full max-w-6xl items-start gap-10 px-5 lg:grid-cols-[0.85fr_1.15fr]">
        <SectionHead
          align="left"
          eyebrow="Honest scope"
          title="Focused today, extensible tomorrow"
          description="OpenPM is not trying to recreate every enterprise suite feature on day one. It is a legible open-source foundation with the core workflows implemented and the scaling boundaries documented."
        />
        <div className="card border-base-300 bg-base-100 overflow-x-auto border">
          <table className="table">
            <thead>
              <tr>
                <th>Capability</th>
                <th>Status</th>
                <th>Notes</th>
              </tr>
            </thead>
            <tbody>
              <ScopeRow
                label="Projects, tasks, labels and comments"
                available
                note="Implemented end-to-end in UI and API."
              />
              <ScopeRow
                label="Boards, table, roadmap and workload"
                available
                note="Multiple views over the same workspace state."
              />
              <ScopeRow
                label="SQLite backup and JSON export"
                available
                note="CLI and API export paths are included."
              />
              <ScopeRow
                label="Authentication and role-based access"
                available={false}
                note="Use a private network or authenticating proxy for now."
              />
              <ScopeRow
                label="Attachments and realtime collaboration"
                available={false}
                note="Natural roadmap extensions documented in the architecture guide."
              />
            </tbody>
          </table>
        </div>
      </div>
    </section>

    <section className="bg-base-200 py-20">
      <div className="mx-auto w-full max-w-6xl px-5">
        <SectionHead
          eyebrow="Documentation"
          title="Read the system before you run it"
          description="The documentation covers the crate boundaries, API contract, deployment topology, security posture and upgrade workflow."
        />
        <div className="mt-12 grid gap-5 md:grid-cols-3">
          {[
            {
              href: '/docs/architecture/',
              icon: PiSquaresFour,
              title: 'Architecture',
              body: 'Understand the Rust crates, SQLite schema, static UI serving model and scaling boundaries.',
            },
            {
              href: '/docs/api/',
              icon: PiListChecks,
              title: 'API reference',
              body: 'Inspect the JSON contract for projects, tasks, members, sprints, labels, comments and activity.',
            },
            {
              href: '/docs/self-hosting/',
              icon: PiRocketLaunch,
              title: 'Self-hosting',
              body: 'Deploy with a release binary, Docker, systemd, a reverse proxy and a durable SQLite volume.',
            },
          ].map((doc) => (
            <Link
              key={doc.href}
              href={doc.href}
              className="card border-base-300 bg-base-100 hover:border-accent/50 group border p-6 no-underline transition-colors">
              <doc.icon className="text-accent h-7 w-7" />
              <h3 className="group-hover:text-accent mt-4 mb-2 text-lg font-semibold transition-colors">
                {doc.title}
              </h3>
              <p className="text-base-content/60 m-0 text-sm leading-relaxed">
                {doc.body}
              </p>
            </Link>
          ))}
        </div>
      </div>
    </section>

    <CTA
      title="Own the system that plans the work"
      description="Fork it, audit it, run it on a small VM and shape it around your team. OpenPM is MIT-licensed and built to stay understandable."
      primary={{ label: 'Star on GitHub', href: GITHUB, external: true }}
      secondary={{ label: 'Read the docs', href: '/docs/' }}
    />
  </main>
);

export default HomePage;
