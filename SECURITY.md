# Security policy

## Supported versions

The `master` branch is supported. Security fixes are applied to the default branch; there are no long-term support release lines.

## Reporting a vulnerability

Do not disclose security vulnerabilities in public GitHub issues.

Please report privately through GitHub's private security advisory workflow for
this repository when available, or contact the maintainer through the channels
listed on <https://github.com/hieudoanm>.

Include reproduction steps, affected versions or commits, platform details, and
any relevant logs with secrets and personal data removed.

## Security posture

OpenPM is a self-hosted project management server:

- project data is user data — authorization checks belong on the server side
  for every operation;
- credentials and tokens must never be logged or committed;
- no telemetry or external data sharing.

## Sensitive areas

Extra review is required for changes involving:

- authentication and session management;
- authorization and multi-tenant data isolation;
- file attachments and upload handling;
- input validation on API boundaries;
- dependency updates.
