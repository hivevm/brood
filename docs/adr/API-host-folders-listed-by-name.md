# API-host-folders-listed-by-name: The API lists the names of the host's folders, so that a UI can offer them for a start

- **Status:** 🟢 accepted
- **Date:** 2026-12-15
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, the folders endpoint of the API, and the start form of the web UI

## Context

A user of the web UI starts a Workspace from a folder of the host, or clones a Git URL into one
(G-5, G-6, G-36). The form takes the folder as typed text, so the user has to know its absolute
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
  [API-host-folder-reads-bounded](API-host-folder-reads-bounded.md) bounds every read of a host
  folder, the listing's included, caps how many run at once, and answers a read the cap refuses
  with `504` as well (Q-6).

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
  The cap of [API-host-folder-reads-bounded §3](API-host-folder-reads-bounded.md) bounds how many.
- Follow-ups: marking the folders that hold a Definition.

## Enforcement

Tests cite this ADR with a `Verifies:` marker.

Tests of `crates/brood-api/tests/api.rs`:

- `the_folders_of_the_host_are_listed_by_name_without_a_file` lists a temporary folder and finds
  its folders sorted, a hidden one and a link to a folder included, and no file. It gets `400` for
  a relative path, and `404` for a missing one and for a file.
- `the_folders_of_the_home_are_listed_where_no_path_is_given` gets the home that the server was
  given.
- `an_empty_or_relative_home_is_no_home_to_list`, which cites SEC-home-via-workspace-and-logins too,
  gets `404` where the home is empty or relative.
- `the_host_folders_endpoint_answers_no_method_that_could_change_one` finds that the endpoint
  answers no method that changes a folder.

Unit tests of `crates/brood-api/src/host_folders.rs`:

- `links_that_hang_are_left_out_and_every_other_folder_is_listed` and
  `many_links_that_take_their_time_are_all_listed` follow the links of a listed folder.
- `each_failure_of_a_read_has_its_status` answers a missing path and a file with `404`, and a
  folder the user may not read with `403`.
- `a_held_folder_is_listed_with_504_under_the_bound_of_its_hold` and
  `a_listing_while_the_bounded_reads_are_all_pending_is_refused_at_once`, which cite
  API-host-folder-reads-bounded too, answer `504` for a folder that does not answer and for a read
  the cap refuses.

A test of `bounded` (`crates/brood-core/src/bounded.rs`, `a_read_that_hangs_is_given_up`) gives up
a read that hangs.

A test of the page in a headless browser (`crates/brood-api/tests/page/mod.rs`,
`the_folder_git_urls_are_cloned_into_is_chosen_among_the_hosts_folders`), which cites
API-settings-file-with-program-keys too, opens the chooser beside the settings' folder for clones
at the folder typed, and takes the folder chosen as if it were typed.

**Not mechanically decidable:** the rest of clause 6, and the `403` of a real folder. No test of the
page covers the button of the start form, the opening at the home, or the hidden names left out
and counted. A test that runs as root may read every folder. The review of a change to the endpoint
or the form checks them.
