# Ticket: Draft the change of G-13 for the properties Brood accepts and does not act on

## What to build

A change of the specification, drafted for the maintainer, who decides it
(NUC-documents-are-fixed §2). G-13 says that `brood up` refuses a property Brood does not
interpret and names each. The accepted API-devcontainer-json-subset-with-features accepts
`shutdownAction` and `hostRequirements` in clause 14, and names them as not acted on. The tests
decide that a definition with them starts, named in the phase `not-applied`; G-13 does not say so.
The *Strategy* and the *Non-Goals* repeat G-13.

The draft, each passage as it reads and as drafted:

- **G-13**, which reads "When a `devcontainer.json` uses a property Brood does not interpret,
  `brood up` shall refuse to start it and name each such property." Drafted: the same, followed
  by "A property an accepted ADR lists as accepted and not acted on shall start, and `brood up`
  shall name it."
- *Strategy*, which reads "It interprets a small subset first and refuses the rest by name; the
  subset grows with need." Drafted: "It interprets a small subset first, accepts by name the few
  properties an ADR lists as not acted on, and refuses the rest by name; the subset grows with
  need."
- *Non-Goals*, the bullet which reads "A complete implementation of the Dev Container
  specification: Brood interprets the subset its Workspaces need, and refuses every property
  outside it by name (G-13)." Drafted: "A complete implementation of the Dev Container
  specification: Brood interprets the subset its Workspaces need, accepts by name the few an ADR
  lists as not acted on, and refuses every other property by name (G-13)."

The change moves no accepted ADR: it states what clause 14 of
API-devcontainer-json-subset-with-features decides.

## Acceptance criteria

- [ ] Given the draft, when the maintainer decides, then `docs/SPECIFICATION.md` carries G-13 as
  decided, or this ticket closes with the reason it stays.
- [ ] Given G-13 as drafted, when the test of `brood-core` that starts a definition with
  `shutdownAction` and `hostRequirements` runs, then it asserts both the start and the naming in
  the phase `not-applied`, and its module cites G-13 with a `Verifies:` marker, so that the new
  sentence has a test that decides it.

## Read first

- Touches: `docs/SPECIFICATION.md`
- G-13, *Strategy*, and *Non-Goals* of the specification;
  API-devcontainer-json-subset-with-features §14.

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the maintainer's (NUC-documents-are-fixed §2).
