# Ticket: the UI allows a Git URL's host ports, or says why it does not

## What to build

`brood up` takes `--allow-host-ports`, by which a Git URL's Definition may bind ports of the host
(SEC-host-ports-refuse-the-engine). The start options of the API have no such field. So the page
cannot start a Git URL whose Definition names host ports, nor start an existing container whose
labels hold them. No ADR says that the UI must not.

The human decides whether the UI offers it. Where it does, the API takes the option and the page
asks for it as it asks for host access. Where it does not, the refusal in the UI names the CLI's
option, and SEC-host-ports-refuse-the-engine says so.

## Acceptance criteria

- [ ] Given the human's decision, when the ticket lands, then a test of the API shows a Git URL's
      start with host ports allowed, or refused with the reason that names the CLI.
- [ ] Given the page, when such a start is refused, then it shows that reason.

## Read first

- Touches: `crates/brood-api/src/lib.rs` (the start options), `crates/brood-api/web/app.js`,
  `crates/brood-cli/src/main.rs` (`--allow-host-ports`), `docs/API.md`
- SEC-host-ports-refuse-the-engine, SEC-host-access-asked-each-start

## Blocked by

- None (can start immediately)

## Mode

with the human: what the UI may allow is a decision of security, and may revise an ADR.
