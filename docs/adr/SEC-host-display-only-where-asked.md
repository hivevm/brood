# SEC-host-display-only-where-asked: A Workspace shows its windows on the host's display only where it is asked to

- **Status:** 🟢 accepted
- **Date:** 2026-12-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood up`, the web UI's start

## Context

A graphical program in a Workspace, such as a Tauri application opening its window through
WebKitGTK, needs a display. G-28 asks that it show its windows on the host's display where the
user, or a local folder's `devcontainer.json`, asks for it, and that a Workspace get no display
otherwise.

Wayland passes file descriptors over its socket. A relay of bytes through the Exec Tunnel cannot
carry them, so the socket itself is bound into the container when it is created. X11 lets every
client read the whole screen and every key typed, in any window of the host. Wayland keeps each
client to its own windows. WebKit renders with the GPU where `/dev/dri` is present, and in
software otherwise.

Brood gives the container the user ids of the host
([ARC-host-ids-for-remote-user](ARC-host-ids-for-remote-user.md)), so the host's sockets are
the container user's own. A Definition from a Git URL is code nobody on the host has read
([SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md)). The
specification's *Threats & Forbidden Actions* forbid giving the host's display to a Workspace
because the `devcontainer.json` of a Git URL asks for it, without the user's instruction.

The display, its sockets, and its devices are fixed when the container is created. A container
created without them cannot take them later.

On 2026-12-07 the maintainer chose Wayland and X11, an opt-in for each Workspace, `/dev/dri`
where present, and a hint rather than a new container where one exists without a display.

## Decision

We will show a Workspace's windows on the host's display only where it is asked to.

1. **Asking.** `brood up --display`, the start of the web UI with its switch, or
   `customizations.brood.display: true` of the Definition ask for the display. The Definition
   asks for a local folder's Workspace alone. A Git URL's needs `--display`.
2. **Wayland.** Where `WAYLAND_DISPLAY` names a socket in `XDG_RUNTIME_DIR`, the socket is bound
   at `/tmp/brood-wayland-0`, and `WAYLAND_DISPLAY` is set to that path.
3. **X11.** Where `DISPLAY` names a local display, `:<n>`, `/tmp/.X11-unix` is bound at the same
   path, and `DISPLAY` is set as on the host. Brood writes a cookie of that display for any host
   name with `xauth`. It keeps it in its state folder, readable by its owner alone, binds it at
   `/tmp/brood-xauthority`, and sets `XAUTHORITY` to it. It writes the cookie again in place at
   each start, since a login of the host makes a new one. `brood rm` removes it, and so does a
   rebuild whose new container gets no display. Without `xauth`, Brood binds no cookie and names
   it.
4. **GPU.** Where `/dev/dri` exists, it is given to the container with the groups of its devices,
   `keep-groups` under rootless Podman.
5. **Record.** The container carries the label `brood.display`. `brood up` asked for the display
   of a container without it names the commands that create it anew, `brood rm` and
   `brood up --display`, and starts it as it is.
6. **Hosts.** Only a Linux host with a Wayland socket or a local X11 display gives it, read from
   the environment of `brood up` or `brood serve`. On another host, the user's ask is refused by
   name. A Definition's ask is named as not given, and the Workspace starts without the display.
7. **Users.** Under a rootless engine, a Workspace whose user did not take the host's IDs is named
   as one the host's sockets and cookie can refuse.

**Out of scope:**

- a display relayed over the tunnel, or to a remote host;
- sound;
- the sandbox of WebKit's own processes, which a project sets up in its Definition.

## Latitude

None.

## Alternatives considered

- **The cookie removed by `brood rm` alone** — an earlier text of clause 3 named no other removal.
  It did not stand: a rebuild whose new container gets no display left the old cookie in the state
  folder.
- **Every Workspace gets the display, as in VS Code** — X11 would give each container the
  screen and keys of the host.
- **X11 over TCP** — the display listens on the network, and its cookie travels in clear.
- **A virtual display in the container, such as Xvfb with VNC** — a second viewer, and no GPU.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- Wayland, `wl_display_connect` and an absolute `WAYLAND_DISPLAY` —
  <https://wayland.freedesktop.org/docs/html/>.
- `xauth(1)`, `nlist` and `nmerge`, and the family `ffff` for any host.
- Podman, `--group-add keep-groups` — <https://docs.podman.io/en/latest/markdown/podman-run.1.html>.

## Consequences

- Positive: a Tauri application in a Workspace opens its window on the host.
- Negative / trade-offs: a Workspace given X11 can read the host's screen and keys, which the
  handbook names.
- Negative / trade-offs: a socket path that changes after the host's next login leaves the
  container's binds stale until it is created anew.
- Negative / trade-offs: a Git URL's Workspace in a volume, under a rootless engine, runs as
  another user than the host's, so the display can refuse it.

## Enforcement

Each test below cites this ADR with a `Verifies:` marker.

- Tests of `brood-core` in `crates/brood-core/src/display.rs` and
  `crates/brood-core/src/workspace.rs` create a container asked for the display, through a display
  of the test's own.
  - They name a Definition's ask on a host without one.
  - They build the container asked for the display: its binds, its variables, its devices and
    groups, and its label.
  - They find a Git URL's Definition alone asking for nothing, and a label of the image speaking
    for no choice of the user.
  - They start a container without the display as it is, and name the way to it.
- Tests of `brood-core` in `crates/brood-core/src/rebuild.rs` carry the display over a rebuild, and
  name its lack.
- A test of `brood-core` in `crates/brood-core/src/workspace.rs`,
  `a_rebuild_whose_new_container_gets_no_display_removes_the_old_cookie`, removes the old cookie
  at a rebuild whose new container gets no display.
- A test of `brood-devcontainer` in `crates/brood-devcontainer/src/brood.rs` reads
  `customizations.brood.display`.
- A test of `brood-api` in `crates/brood-api/tests/api.rs` tells a client whether a Workspace and
  the host have a display.
