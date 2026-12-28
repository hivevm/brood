# Vendored files of the web UI

Files of pinned releases, unchanged, each checked against `SHA256SUMS` by a test of `brood-api`
([API-ui-through-local-http-api §6](../../../../docs/adr/API-ui-through-local-http-api.md)).

| File | Package | Version | From |
|------|---------|---------|------|
| `xterm.mjs`, `xterm.css` | `@xterm/xterm` | 6.0.0 | <https://registry.npmjs.org/@xterm/xterm/-/xterm-6.0.0.tgz>, `lib/xterm.mjs` and `css/xterm.css` |
| `addon-fit.mjs` | `@xterm/addon-fit` | 0.11.0 | <https://registry.npmjs.org/@xterm/addon-fit/-/addon-fit-0.11.0.tgz>, `lib/addon-fit.mjs` |
| `facet/` | facet, design Compact, with Lit and the typeface Inter | 0.1.0-rc.5 | <https://github.com/hivevm/facet/releases/download/v0.1.0-rc.5/facet-compact-0.1.0-rc.5.tar.gz>, unpacked |

The scripts are MIT-licensed; their licenses are `LICENSE-xterm` and `LICENSE-addon-fit`. The
page's typeface is facet's, Inter, which its bundle carries with its licence.

facet's browser bundle is the folder `facet/`, unpacked from its archive and checked against the
release's `SHA256SUMS`; the bundle's own `SHA256SUMS` in the folder records every other file, and
`build.rs` embeds what a page loads from it. facet is under the Apache License 2.0 (`facet/LICENSE`,
`facet/NOTICE`), Lit under the BSD 3-Clause licence (`facet/licenses/`), and Inter under the SIL
Open Font License 1.1 (`facet/fonts/Inter-OFL.txt`). To update facet, replace the folder with the
new release's in one reviewed change.

To update a file, replace it with that of the new release, and its line in `SHA256SUMS` and in this
table, in one reviewed change.
