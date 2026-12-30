# Self-hosting

OpenPM is designed to run on a small VM, home server or private container host.
The production topology can be a single Rust process serving both the JSON API
and the exported static UI.

## Build and run

```bash
pnpm install
pnpm build
cargo build --release -p pm

PM_DATA=/var/lib/openpm \
PM_WEB_DIST=/opt/openpm/web \
PM_SEED_DEMO=false \
PORT=8080 \
./target/release/pm serve
```

Open `http://localhost:8080`. The API is available beneath the same origin at
`/api/*`, so the production browser build does not need a separate API host. Set
`NEXT_PUBLIC_PM_API_URL` before `pnpm build` only when intentionally hosting the
API elsewhere.

## First-run setup

On a fresh installation, the UI presents a one-time setup screen that creates
the initial administrator account (name, email and a password of at least eight
characters). Additional users are created from the in-app Users screen by an
administrator; there is no public sign-up. For scripted provisioning, the same
flow is available through `POST /api/auth/setup` exactly once.

## Data and backups

The required persistent state lives in the SQLite data directory:

```text
$PM_DATA/open-pm.db
$PM_DATA/open-pm.db-wal
$PM_DATA/open-pm.db-shm
$PM_DATA/attachments/
```

Default: `~/.open.pm`. The `attachments` directory contains uploaded file
bytes keyed by attachment id; metadata lives in SQLite. Back up both together.

A live logical export can be created without stopping the service:

```bash
PM_DATA=/var/lib/openpm pm export /backups/openpm-$(date +%F).json
```

The export contains users (without password hashes), attachment metadata and
all workspace content, but not attachment file bytes — archive
`$PM_DATA/attachments/` alongside it for a complete backup.

For byte-level SQLite backups, prefer SQLite's backup semantics or copy all
three database files while the service is stopped.

Restore/import is intentionally not implemented yet; the export shape is stable
API surface and a future `pm import` command should validate a schema version
before writing.

## Container deployment

Build the all-in-one image:

```bash
docker build -t openpm .
docker run -d --name openpm -p 8080:8080 -v openpm-data:/data openpm
```

Compose is also included:

```bash
docker compose up --build -d
```

The image contains only the release `pm` binary, exported static assets and CA
certificates. SQLite state belongs in the `/data` volume. Set
`PM_SEED_DEMO=false` before first boot for an empty production workspace.

### Published images

`.github/workflows/docker.yaml` builds multi-arch (`linux/amd64` and
`linux/arm64`) images on every master push and version tag, publishing to
`ghcr.io/<owner>/openpm` with `latest`, semver and commit-sha tags. Pull
instead of building locally:

```bash
docker run -d --name openpm -p 8080:8080 -v openpm-data:/data \
  ghcr.io/hieudoanm/openpm:latest
```

## Kubernetes

Kustomize manifests live in `deploy/k8s/`:

```bash
kubectl apply -k deploy/k8s
```

The stack contains a namespace, single-replica deployment, ClusterIP service,
5 Gi persistent volume claim, configuration and an example nginx ingress.
Before applying, edit:

- `deploy/k8s/ingress.yaml` — real hostname, TLS and your ingress class; remove
  it from `kustomization.yaml` if you expose the service differently
- `deploy/k8s/configmap.yaml` — `seed-demo` must be `"false"` for production
- `deploy/k8s/deployment.yaml` — pin the image to a semver tag instead of
  `latest` for controlled upgrades

SQLite is embedded and single-writer, so the deployment is deliberately
pinned to **one replica** with a `Recreate` strategy — do not scale it. For
HA-style hosting put the volume on fast network storage and rely on the
deployment's restart behavior rather than replication.

OIDC single sign-on is wired through an optional `openpm-oidc` secret:

```bash
kubectl -n openpm create secret generic openpm-oidc \
  --from-literal=issuer=https://idp.example.com \
  --from-literal=client-id=openpm \
  --from-literal=client-secret=...
```

Backups in Kubernetes are volume snapshots of the `openpm-data` PVC, or an
occasional `kubectl exec` running `pm export` (see
[Data and backups](#data-and-backups)).

## systemd service

```ini
[Unit]
Description=OpenPM
After=network.target

[Service]
Type=simple
User=openpm
Group=openpm
WorkingDirectory=/opt/openpm
Environment=HOST=127.0.0.1
Environment=PORT=8080
Environment=PM_DATA=/var/lib/openpm
Environment=PM_WEB_DIST=/opt/openpm/web
Environment=PM_SEED_DEMO=false
ExecStart=/usr/local/bin/pm serve
Restart=on-failure
RestartSec=2

[Install]
WantedBy=multi-user.target
```

Create the data directory with restrictive ownership:

```bash
sudo install -d -o openpm -g openpm -m 750 /var/lib/openpm
sudo install -d -o openpm -g openpm -m 755 /opt/openpm/web
```

Copy the contents of `packages/apps/cross/tauri/out` into `/opt/openpm/web` after each UI
build. Copy the release binary to `/usr/local/bin/pm`.

## Reverse proxy example

```nginx
server {
    listen 443 ssl http2;
    server_name pm.example.com;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Proto https;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    }
}
```

Because API and UI share an origin, no separate API proxy location is required
in the default deployment.

## Single sign-on

OpenPM optionally delegates authentication to any OpenID Connect provider
(Authentik, Keycloak, Pocket ID, Entra ID, …). Set:

```bash
PM_OIDC_ISSUER=https://id.example.com
PM_OIDC_CLIENT_ID=openpm
# optional, for confidential clients:
PM_OIDC_CLIENT_SECRET=…
# optional overrides:
PM_OIDC_DEFAULT_ROLE=member   # default viewer
PM_OIDC_LABEL="Company SSO"
```

Register a redirect/callback URI of `<public base URL>/api/auth/oidc/callback`
with the provider. OpenPM derives the public base URL from the `Host` and
`X-Forwarded-Proto`/`X-Forwarded-Host` headers, so reverse proxies must forward
them (the nginx example below already does). The sign-in screen shows an SSO
button automatically once configured. First-time SSO users are provisioned
with `PM_OIDC_DEFAULT_ROLE`; promote them in the Users screen as needed.
Password sign-in remains available for break-glass access.

## Security posture

The application ships with built-in authentication and role-based access
control:

- passwords are hashed with bcrypt
- sessions are random tokens stored server-side with 30-day expiry, delivered
  in an `HttpOnly` cookie or returned for bearer-token clients
- roles (`admin`, `member`, `viewer`) are enforced by middleware on every API
  route
- CORS is restricted to localhost development origins

Current limitations are explicit:

- no per-workspace tenancy yet
- no rate limiting or lockout on repeated login attempts yet
- comments and activity are not immutable audit storage

Internet-facing deployments should still terminate TLS at a reverse proxy. For
highly exposed environments consider additional network-level access controls
(VPN or identity-aware proxy) as defense in depth.

## Upgrades

1. Export the workspace.
2. Stop the service.
3. Replace the `pm` binary and static web assets.
4. Start the service; migrations run idempotently at boot.
5. Verify `/api/health` and the dashboard.

Before upgrading across several versions, test against a copy of the data
directory.

## Split deployment

The default integrated deployment is simplest, but the UI is only static files.
You can host `packages/apps/cross/tauri/out` on any static web server and rebuild it with:

```bash
NEXT_PUBLIC_PM_API_URL=https://pm-api.internal.example pnpm build
```

In that topology, expose the API separately and keep the same reverse-proxy
access controls in place.

## Email integration (optional)

- `PM_SMTP_URL` — `smtps://user:pass@smtp.example.com:465` or `smtp://host:587`; enables assignment notification emails
- `PM_SMTP_FROM` — sender identity, defaults to `OpenPM <openpm@localhost>`
- `PM_INBOUND_EMAIL_TOKEN` — shared secret enabling `POST /api/inbound-email`, so a mail provider webhook (Mailgun, Postal, a forwarding lambda) can file emails as tasks in a project
