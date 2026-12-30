/**
 * E2E screenshot capture — serves the production bundle through the real
 * `pm` server (seeded demo workspace) and saves authenticated workspace
 * views into ../screenshots/.
 *
 * Usage: pnpm e2e:screenshots
 * Requires the `pm` binary: `cargo build -p pm` from the repo root first.
 */

import { spawn } from 'node:child_process';
import { mkdir, mkdtemp, rm, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const REPO = fileURLToPath(new URL('../../../../..', import.meta.url));
const SHOTS_DIR = join(ROOT, 'screenshots');
const PM_BIN = join(REPO, 'target', 'debug', 'pm');
const PORT = 18085;

async function waitForServer(url, tries = 50) {
  for (let i = 0; i < tries; i++) {
    const ok = await fetch(url)
      .then((r) => r.ok)
      .catch(() => false);
    if (ok) return;
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`server did not come up at ${url}`);
}

if (!(await stat(PM_BIN).catch(() => null))?.isFile()) {
  throw new Error(`pm binary not found at ${PM_BIN}; run cargo build -p pm first`);
}

await mkdir(SHOTS_DIR, { recursive: true });
const dataDir = await mkdtemp(join(tmpdir(), 'pm-shots-'));
const env = {
  ...process.env,
  PM_DATA: dataDir,
  PM_WEB_DIST: join(ROOT, 'out'),
  PORT: String(PORT),
};

const seed = spawn(PM_BIN, ['seed'], { env, stdio: 'ignore' });
await new Promise((resolve, reject) => {
  seed.on('exit', (code) => (code === 0 ? resolve() : reject(new Error('seed failed'))));
});

const server = spawn(PM_BIN, ['serve'], { env, stdio: 'ignore' });
const base = `http://127.0.0.1:${PORT}`;

try {
  await waitForServer(base);
  // bootstrap admin + session (same contract the UI uses)
  await fetch(`${base}/api/auth/setup`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ email: 'demo@open.pm', password: 'demo-password-123', name: 'Demo Admin' }),
  });

  const browser = await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
  const login = await ctx.request.post(`${base}/api/auth/login`, {
    data: { email: 'demo@open.pm', password: 'demo-password-123' },
  });
  if (!login.ok()) throw new Error('login failed');
  const page = await ctx.newPage();
  await page.addInitScript(() => window.localStorage.setItem('openpm-workspace', 'ws-default'));

  const shots = [
    ['workspace', '/', 'Dashboard'],
    ['board', '/', 'Board'],
    ['table', '/', 'Table'],
    ['roadmap', '/', 'Roadmap'],
  ];

  await page.goto(base, { waitUntil: 'networkidle' });
  await page.waitForTimeout(2000);

  for (const [index, [name, , nav]] of shots.entries()) {
    if (index > 0) {
      await page.getByRole('link', { name: nav }).first().click().catch(() => {});
      await page.waitForTimeout(1500);
    }
    const file = `${String(index).padStart(2, '0')}-${name}.png`;
    await page.screenshot({ path: join(SHOTS_DIR, file) });
    console.log(`saved screenshots/${file}`);
  }
  await browser.close();
} finally {
  server.kill();
  await rm(dataDir, { recursive: true, force: true });
}
