# Ticket: Q-4 says which hosts, engines, and containers are measured

## What to build

A drafted change of the specification. The specification is the human's; this ticket proposes
wording, and the human lands it or declines it.

Q-4 asks that the same `brood` work with Docker and Podman on Linux and macOS hosts, against Linux
containers on x86_64 and aarch64. It is measured by the CI matrix and, where CI cannot reach, a
checklist in the pull request. What the tests decide differs:

- CI runs Q-4's checklist on Linux x86_64 hosts alone, against Docker, rootful and rootless
  Podman, and Kiri. No workflow runs a macOS host, and no workflow runs an aarch64 container.
- The release ships a binary for x86_64 Linux hosts alone
  (OPS-releases-on-version-path-tags names other hosts out of scope). The handbook says so, as
  the spec `user-handbook` asked: "states where Q-4's portability stands today".
- No pull request recorded a checklist on macOS.

Evidence, from the design revision of `user-handbook`: the plan's hand-off named Q-4 as unsure,
"Q-4 names macOS hosts, while the release ships for x86_64 Linux alone", and the handbook states
the gap rather than closing it.

The human chooses one of two directions:

1. Q-4 says what is measured, and macOS hosts and aarch64 containers wait for a goal of their
   own. Proposed wording:

   > **Q-4** — Portability: the same `brood` works with Docker, rootful and rootless Podman, and
   > Kiri on Linux hosts on x86_64, against Linux containers on x86_64. Measured by the CI matrix.

2. Q-4 stays as written, and tickets add a measure for each part no test decides: a macOS host,
   and an aarch64 container.

## Acceptance criteria

- [ ] Given the human's decision, then `docs/SPECIFICATION.md` reads as decided, and the change
      names each accepted ADR it moves.
- [ ] Given Q-4 changed, then each test and workflow that cites Q-4 still decides its text.

## Read first

- Touches: `docs/SPECIFICATION.md`
- The accepted ADRs that cite Q-4: ARC-host-ids-under-every-engine,
  ARC-images-built-from-dockerfile, ARC-features-fetched-and-committed,
  OPS-server-linked-static-musl, OPS-rust-workspace-with-cargo.
  ARC-host-ids-under-every-engine names macOS out of scope; the others cite Q-4 for Docker and
  Podman alike, or for two architectures of the Brood Server.
- `.github/workflows/podman.yml`, `.github/workflows/kiri.yml`, `scripts/check-integration.sh`
  `--checklist`; the handbook's *Requirements*.
- NUC-documents-are-fixed §2.

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the human's (NUC-documents-are-fixed §2).

Decided by the maintainer on 2026-12-07: direction 1, Q-4 says what is measured.
