# Ticket: the notes of a release name what an API client meets

## What to build

The notes of the releases 0.10.0 and 0.10.1 cost three and five must-fix findings of review. Both
times the notes left out what a client of the HTTP API meets, such as a changed field or a new
`504`. They also overstated a bound, and named changes a user cannot follow. *Cutting a release* of
`CONTRIBUTING.md` and `scripts/sensor-release-notes.sh` decide the notes of the template's
releases: what a derived project acts on, from each hand-off. *Releases of Brood* says how
Brood's own release is cut and built, and nothing of what its notes name for a user or a client
of the API.

A list of what the notes name, beside where they are written: the changes of the API's answers
and status codes, of the Brood Server's protocol, and of the CLI, each by its criterion or ADR,
and the bounds as the ADRs state them. The human decides where it stands. One choice is an entry
of `docs/CONVENTIONS.md`. Another is a section of `docs/API.md` that the notes of a release follow.

Evidence: the reviews of #125 (release 0.10.0: 3 must-fix, 4 lesser) and #134 (release 0.10.1:
5 must-fix).

## Acceptance criteria

- [ ] Given the next release, when its notes are written, then a reviewer finds no API change of
      the range left out, by the list.

## Read first

- Touches: `docs/CONVENTIONS.md` or `docs/API.md`
- NUC-releases-are-semver-tags; the bodies of #125 and #134

## Blocked by

- None (can start immediately)

## Mode

with the human: where the list stands, and whether a release's procedure is the project's or the
template's, are the human's.
