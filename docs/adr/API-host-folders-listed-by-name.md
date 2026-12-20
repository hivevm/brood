# API-host-folders-listed-by-name: The API lists the names of the host's folders, so that a UI can offer them for a start

- **Status:** 🟢 accepted
- **Date:** 2026-12-15
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, the folders endpoint of the API, and the start form of the web UI

## Context

A user of the web UI starts a Workspace from a folder of the host, or clones a Git URL into one
(G-3, G-4, G-10). The form takes the folder as typed text, so the user has to know its absolute
path. The maintainer asked for a chooser.

Forces:

- **A browser hides paths.** A page that lets the user choose a folder receives its files or a
  handle, never its absolute path. Brood needs the path to mount the folder.
- **The API is the only way.** A UI must not reach the host past the API
  ([API-ui-through-local-http-api §1](API-ui-through-local-http-api.md)), whose other listings show
  only folders inside a Workspace.
- **Names reveal something.** A list of folders tells which projects and which users a host holds.
  Whoever holds the token can already start any folder of the host, and read it in the Workspace.
- **A read may hang.** A folder on a network mount that does not answer blocks whoever reads it.

On 2026-12-15 the maintainer chose a dialog in the web UI, every folder Brood's user may read, no
creation of folders, and the volume for a clone without a folder, as before.

## Decision

We will list the folders inside one folder of the host through the API, by their names alone.

1. **Endpoint.** `GET /api/v1/host/folders?path=<path>` answers the path it listed, its parent,
   and the names of the folders in it, sorted. Without `path` it lists the home of the user that
   runs `brood serve`. The parent of `/` is empty.
2. **Names alone.** The answer holds no file, no content, no size, and no owner. A symbolic link
   that leads to a folder counts as a folder. An entry that cannot be examined is left out.
3. **Read-only.** The API must not create, rename, or remove a folder of the host.
4. **Reach.** The endpoint lists each folder that the user of `brood serve` may read, hidden ones
   included. It must gain no rights beyond that user's.
5. **Failures.**
   - A relative path is answered with `400`.
   - A path that is not there, or that is no folder, is answered with `404`.
   - A folder the user may not read is answered with `403`.
   - A folder that does not answer within 10 seconds is answered with `504`.
6. **The web UI.** The start form offers a button beside the folder that opens the chooser.
   - It opens at the folder typed, or at the home where that cannot be listed.
   - It leaves out names that begin with a dot, and says how many it left out.
   - Typing a path stays possible.

**Out of scope:**

- creating a folder;
- marking the folders that hold a `devcontainer.json`;
- choosing a file.

## Latitude

None.

## Alternatives considered

- **The desktop's own dialog, opened by `brood serve`** — it is familiar, and it lists nothing
  through the API. It needs a graphical session and a program such as `zenity` or a desktop portal.
  Another client of the API could not use it.
- **The browser's own chooser** — `showDirectoryPicker` gives a handle and `webkitdirectory` gives
  the files. Neither gives the absolute path.
- **The home alone** — it reveals less. Projects on another disk would have to be typed, and the
  token already opens them.
- **Creating folders as well** — it saves a step before a clone. The endpoint would then write on
  the host, while a clone makes its subfolder itself.
- **Suggestions while typing, from the same list** — it needs the same endpoint, and does not help
  a user who does not know where the project lies. It can be added later without a decision.
- **No chooser** — the form works with typed paths, and the user looks them up elsewhere.

## Sources / Prior art

- File System Access, `FileSystemHandle.name` —
  <https://wicg.github.io/file-system-access/>. Recalled, not read again for this decision: a
  handle carries a name and no path.
- [API-ui-through-local-http-api](API-ui-through-local-http-api.md): the token, the `Origin`, and
  the `Host` that guard every endpoint.
- The code of `brood-api`: `checked_start` takes any absolute folder of the host.

## Consequences

- Positive: a user starts a project without knowing its path by heart.
- Positive: another UI can offer the same chooser.
- Negative / trade-offs: whoever holds the token can list the names of the host's folders without
  starting a container. Starting one already reaches more.
- Negative / trade-offs: where `brood serve` runs in a container itself, the list shows that
  container's folders and not the host's.
- Negative / trade-offs: a read that hangs keeps a thread after its `504`, until the mount answers.
- Follow-ups: marking the folders that hold a Definition.

## Enforcement

Tests of `crates/brood-api/tests/api.rs` cite this ADR with a `Verifies:` marker:

- A test lists a temporary folder and finds its folders sorted, a hidden one and a link to a folder
  included, and no file.
- A test without `path` gets the home that the server was given.
- A test gets `400` for a relative path, and `404` for a missing one and for a file.
- A test finds that the endpoint answers no method that changes a folder.

**Not mechanically decidable:** clause 6, the `403`, and the `504`. The repository runs no test in a
browser. A test that runs as root may read every folder, and none can make a mount hang. The review
of a change to the endpoint or the form checks them.
