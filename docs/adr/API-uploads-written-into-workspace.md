# API-uploads-written-into-workspace: The API writes a file the user hands over into a folder of its own in the Workspace

- **Status:** 🟢 accepted
- **Date:** 2026-12-18
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, the uploads endpoint of the API, and the Claude chat of the web UI

## Context

A user of the web UI's Claude chat wants to show Claude Code a file of their own, such as a
screenshot (G-33, G-36). Claude Code reads files in the Workspace, and the browser holds the file on
the host. The API reads files of a Workspace and writes none.

Forces:

- **The API is the only way.** A UI must not reach a Workspace past the API
  ([API-ui-through-local-http-api §1](API-ui-through-local-http-api.md)).
- **Claude Code asks outside its folder.** It reads without asking within its working directories
  alone. Headless, it cannot ask, so a file elsewhere may be denied to it.
- **The folder is the user's project.** For a local source it lies on the host, under git.
- **The name comes from outside.** A name with `/` or a leading dot could reach another file.

## Decision

We will write each file that a client uploads into `.brood/uploads/` of the Workspace's folder,
under a name that Brood makes.

1. **Endpoint.** `POST /api/v1/workspaces/{name}/uploads?name=<name>` takes the file as its body and
   answers its path and size.
2. **Name.** The file is named by a time no other upload of the server has, and the last part of the
   name given. Each character of it but ASCII letters, digits, `.`, `-`, and `_` is replaced, and
   leading dots go. An upload must not replace another one of the same `brood serve`.
3. **Git.** A `.gitignore` of `*` beside the files keeps them out of git.
4. **Size.** A body of more than 20 MiB is refused with `413`.
5. **Rights.** The file is written by the Brood Server with the rights of the Workspace's user. The
   API must gain no rights beyond that user's.
6. **No other write.** No other endpoint of the API must take the content of a file to write into a
   Workspace.
7. **No cleanup.** Brood removes no upload. The user deletes them.

**Out of scope:**

- uploads of folders;
- files that Claude Code or a terminal writes, as any command in the Workspace does.

## Latitude

None.

## Alternatives considered

- **`/tmp` of the container** — it leaves the project untouched. Claude Code treats it as outside
  its folder, and the file goes with the container, though the conversation names it.
- **The file inside the prompt** — nothing is written. The headless prompt is an argument of a
  process, which is text and limited in length.
- **A write to any path** — it serves an editor too. It lets one wrong request replace any file of
  the project.
- **Removal after the answer** — it keeps the folder small. A later prompt of the conversation may
  name the file again.
- **No upload** — the user copies the file into the project by hand.

## Sources / Prior art

- Claude Code, *Configure permissions*, on working directories and read-only tools —
  <https://code.claude.com/docs/en/permissions>.
- [API-ui-through-local-http-api](API-ui-through-local-http-api.md): the token, the `Origin`, and
  the `Host` that guard every endpoint.
- The code of `brood-api` and `brood-server`: the write runs as the Workspace's user and follows
  symbolic links.

## Consequences

- Positive: a screenshot reaches Claude Code by paste, drop, or choice.
- Positive: any other client of the API can hand over a file the same way.
- Negative / trade-offs: the project's folder gains `.brood/`, which grows until the user
  empties it.
- Negative / trade-offs: two `brood serve` at once may give two uploads one name, where time and
  name are the same; the later one stays.
- Negative / trade-offs: an editor for files in the web UI needs an ADR that supersedes this one.
- Negative / trade-offs: the write follows a symbolic link at `.brood/uploads`, which a repository
  may hold. It reaches only what the Workspace's user may write, as any command of that repository
  does.
- Follow-ups: a button that empties the folder.

## Enforcement

Three tests of `brood-api` cite this ADR with a `Verifies:` marker:

- `an_upload_lands_under_the_uploads_folder_by_a_name_of_its_own` in `crates/brood-api/tests/api.rs`
  checks the folder, the name, the `.gitignore`, and the refusal past 20 MiB.
- `no_two_uploads_get_one_time` in `crates/brood-api/src/lib.rs` checks that uploads stay apart.
- `the_chat_shows_the_images_of_prompts_and_results_and_the_files_handed_over` in
  `crates/brood-api/tests/page/mod.rs` runs the page in a headless Chromium. It checks that the
  chat shows the files handed over.

**Not mechanically decidable:** clauses 5 to 7. The review of a change to the API's writes checks
them.
