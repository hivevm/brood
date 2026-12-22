# SEC-logins-given-by-trusted-sources: A Git URL's Workspace gets the logins that the user's list of trusted sources names, for a clone Brood recorded

- **Status:** ⚪ superseded by [SEC-logins-one-source-per-program](SEC-logins-one-source-per-program.md)
- **Date:** 2026-12-19
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code

## Context

The user chooses each new Workspace's logins, and a Git URL's gets none unless the user says
otherwise ([SEC-logins-chosen-per-workspace §2](SEC-logins-chosen-per-workspace.md), G-34). A NUC
project binds `~/.claude` in its Definition. Started by its Git URL, it is refused until the user
repeats the start with `--logins host`. On 2026-12-18 and 2026-12-19 this met the maintainer with
two repositories of their own, once in the volume and once with `--into`. A question that returns
for each of one's own repositories is answered without reading. It then protects nothing where it
matters, at a repository nobody has read.

A repository cloned from a Git URL is not trusted beyond its own Workspace (*Threats & Forbidden
Actions*). So a login may reach it only by an instruction of the user. A default for all URLs is
none: it holds for code nobody chose. An entry that names the repository or its owner is one.

On 2026-12-19 the maintainer chose four things:

- an entry names one repository or all repositories of an owner;
- each entry names its own choice of logins;
- the trust covers logins alone, and no other protection of a Git URL;
- the CLI and the web UI both change the list.

A list of trusted URLs needs a clone that is what it says. Brood reuses a clone whose `origin` is
the URL ([ARC-git-urls-cloned-by-helper §3](ARC-git-urls-cloned-by-helper.md)). An agent in a
Workspace can rewrite its own clone's `origin`. A Definition that mounts the whole volume
`dc-projects` reaches every other clone. Either way a repository nobody trusts could pass as a
trusted one. The maintainer asked to close this gap in the same decision.

## Decision

We will let the user list trusted Git sources, each with its choice of logins. Only a clone that
Brood made and recorded gets them.

1. **A choice for a Git URL.** A Git URL's new Workspace gets the choice of the trusted source that
   matches it (clause 2), cloned into the volume or by `--into`. Where none matches, it gets `none`.
   An option of the call wins over the entry.
2. **Trusted sources.** The setting `logins.trusted` maps each trusted source to a choice of
   [SEC-logins-chosen-per-workspace §2](SEC-logins-chosen-per-workspace.md). Without an entry, no
   Git URL is trusted.
   - An entry is `<host>/<path>`, such as `github.com/hivevm/brood`, or `<host>/<path>/*`, such as
     `github.com/hivevm/*`. The path has at least one segment, so no entry covers a whole host.
   - `*` stands for exactly one last segment. Brood must refuse an entry with a `*` elsewhere.
   - Brood must match the URL the user gave, and nothing the repository says. It compares the host
     without regard to case, and the path exactly, without a trailing `/` or `.git`.
   - Only a URL of `https`, of `ssh`, or of the form `user@host:path` can match. One with a port, a
     query, a fragment, a `%`, or an empty, `.`, or `..` segment must match no entry. Neither must
     one whose user or password holds more than letters, digits, `.`, `_`, `~`, and `-`.
   - Where two entries match, the one without `*` wins. An entry may name `none`, which takes one
     repository out of its owner's entry.
3. **Logins alone.** A match gives the choice of logins and nothing else. The source stays a Git URL
   for every other rule, such as those for `initializeCommand`, the host's ports, its display, and
   the files Brood reads.
4. **Named and confirmed.** Where a match gives a new container its logins, `brood up` and the API's
   start must name the entry and its choice in the phase `logins-trusted`. The web UI must ask
   before it adds an entry that gives a login. It must ask too before a removal leaves a source to
   an entry that covers it. `brood logins trust <source> <choice>` adds an entry, and
   `brood logins untrust <source>` removes it. A removed entry changes no container that exists
   ([SEC-logins-chosen-per-workspace §5](SEC-logins-chosen-per-workspace.md)).
5. **A clone Brood knows.** The logins of a trusted source go only to a clone that Brood made from
   that URL, and that no Workspace of another URL reaches:
   - With each new clone of a Git URL, Brood must write a random mark of 128 bits into the clone's
     `.git/config`. Before a Workspace mounts the clone, Brood must record the mark with the URL in
     the file `clones.json`. It lies beside the settings, with the mode `0600`.
   - Where Brood cannot write the record, it makes the clone all the same, without a mark.
   - The record must not hold a password that stands in the URL.
   - A reused clone gets the choice of a trusted source only where its mark is recorded for its
     folder and for that URL. Another form of the URL counts as the same one where clause 2 reads
     the same host and path in both. Otherwise the clone gets `none`, and the phase
     `logins-withheld` must say why and name `--logins`. Brood must follow no symbolic link to the
     clone's `.git/config`.
   - Brood must refuse a clone whose mark is recorded for another URL, whatever the choice.
   - Brood must create no container from a Git URL's Definition that mounts the volume `dc-projects`
     without the subpath of its own clone, whatever the choice. A Feature's mount counts too.
   - Where the choice is not `host`, Brood must also refuse a host path that reaches the folder of
     that volume or of another recorded clone. The same holds for the folder around its own clone
     and for the one `start.cloneInto` names. With the host's logins, a Workspace may mount the
     whole home, which holds `clones.json` itself.
   - [SEC-logins-chosen-per-workspace §4](SEC-logins-chosen-per-workspace.md) keeps `clones.json`
     from a Workspace as it keeps the settings.

**Out of scope:**

- trust in a branch, a commit, or a signature, and a check of who wrote what a repository holds;
- trust that covers the host's commands, ports, or display.

## Latitude

None.

## Alternatives considered

- **The question at each start** — an earlier decision gave a Git URL's Workspace a login only where
  the user named it at that start. It did not stand: the user confirms it for each repository of
  their own until they no longer read it.
- **Remember the consent for one repository** — nobody writes a pattern, and nothing new is trusted
  unseen. An owner with many repositories answers once for each. An entry without `*` does the same.
- **Single repositories alone, without `*`** — the narrowest list, with one entry for each
  repository.
- **A trusted source counts as a local folder** — one rule for both, but its `initializeCommand`
  would run on the host unasked, as the user.
- **A trusted source gets `logins.default`** — no choice for each entry, so work and private
  repositories would share one login.
- **Trust the clone's `origin`** — nothing to record, but an agent in a Workspace writes the
  `.git/config` of its clone.
- **Record the clone's place in place of a mark** — no mark in the clone. But Docker and Podman each
  have a volume `dc-projects`, and a place in one would pass for the same place in the other.
- **Clone anew at each start of a trusted URL** — no record at all, but work not pushed is lost.

## Sources / Prior art

- Visual Studio Code, *Workspace Trust*: a trusted parent folder covers its subfolders —
  <https://code.visualstudio.com/docs/editing/workspaces/workspace-trust>, read on 2026-12-19.
- Git, `safe.directory`: a list of the user's alone, which a repository cannot change, where a
  trailing `/*` covers the repositories below — <https://git-scm.com/docs/git-config>, read on
  2026-12-19.
- GitHub Codespaces, *GPG verification*: a selected list of trusted repositories is recommended over
  all —
  <https://docs.github.com/en/codespaces/managing-your-codespaces/managing-gpg-verification-for-github-codespaces>,
  read on 2026-12-19.

## Consequences

- Positive: a NUC project of a trusted owner starts by its URL without a further option.
- Positive: the question that remains is for a source the user has not named, where it matters.
- Positive: a clone with a forged `origin` is refused for `--logins host` too, while it keeps its
  mark. Without a mark it passes there as before, since older clones have none.
- Negative / trade-offs: an entry with `*` trusts repositories that do not exist yet. Whoever may
  create one under that owner, or push to one, can write a Definition that reaches the login.
- Negative / trade-offs: the user confirms once and reads no later change of the Definition.
- Negative / trade-offs: a clone made before this decision has no mark. It starts without a login
  once more, until the user names `--logins` or Brood clones it anew.
- Negative / trade-offs: a Git URL's Definition that mounts the whole volume, as one written for VS
  Code may, no longer starts. A container made before keeps its mounts until it is removed.
- Negative / trade-offs: an agent in a trusted repository's own Workspace can change its Definition.
  The next new container of that clone then starts by the changed one.
- Negative / trade-offs: a Git URL's Definition may still bind other folders of the host, as before.
  One that binds an engine's own files can reach any clone. One that binds a folder first named by
  `--into` later can reach the clones made there.
- Negative / trade-offs: a bind from within a clone on the host is resolved by the engine at each
  start of the container. An agent can put a symbolic link there meanwhile, as before.
- Negative / trade-offs: an entry names no user of an `ssh` URL. On a host where a path lies in the
  user's home, the same entry covers each user's repository.
- Follow-ups: a check of a container's binds before it starts again.

## Enforcement

Each test cites this ADR with a `Verifies:` marker. They lie in `crates/brood-core/src/trust.rs`,
`crates/brood-core/src/clones.rs`, `crates/brood-core/src/workspace.rs`,
`crates/brood-api/tests/api.rs`, and `crates/brood-cli/tests/settings.rs`, and check these:

- a table of URLs and entries in `crates/brood-core/` holds each form that matches;
- the same table holds those that must not match: `https://github.com@evil.example/hivevm/x`,
  `https://github.com.evil.example/hivevm/x`, a port, a `..`, and a path one level below the `*`;
- the entry without `*` wins, and `none` takes a repository out;
- a trusted URL starts with the logins of its entry, in the volume and with `--into`, and an option
  of the call wins over the entry;
- a trusted URL still runs no `initializeCommand`, and reaches no port and no display of the host;
- the phase `logins-trusted` names the entry, and an existing container keeps its logins;
- a profile that an entry names is not removed;
- a reused clone gets the trusted logins with its recorded mark, and none without it;
- a clone with a forged `origin`, whose mark is recorded for another URL, is refused;
- a Git URL's Definition that mounts the whole volume, another clone's subpath, or the folder of
  another clone on the host is refused;
- the web UI's script asks before it adds an entry.
