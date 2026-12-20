# Vendored files of the web UI

Files of pinned releases, unchanged, each checked against `SHA256SUMS` by a test of `brood-api`
([API-ui-through-local-http-api §6](../../../../docs/adr/API-ui-through-local-http-api.md)).

| File | Package | Version | From |
|------|---------|---------|------|
| `xterm.mjs`, `xterm.css` | `@xterm/xterm` | 6.0.0 | <https://registry.npmjs.org/@xterm/xterm/-/xterm-6.0.0.tgz>, `lib/xterm.mjs` and `css/xterm.css` |
| `addon-fit.mjs` | `@xterm/addon-fit` | 0.11.0 | <https://registry.npmjs.org/@xterm/addon-fit/-/addon-fit-0.11.0.tgz>, `lib/addon-fit.mjs` |
| `figtree.woff2` | `@fontsource-variable/figtree` | 5.3.1 | <https://registry.npmjs.org/@fontsource-variable/figtree/-/figtree-5.3.1.tgz>, `files/figtree-latin-wght-normal.woff2` |

The scripts are MIT-licensed; their licenses are `LICENSE-xterm` and `LICENSE-addon-fit`. The font
Figtree is under the SIL Open Font License 1.1, `LICENSE-figtree`. It holds the Latin letters,
umlauts included, in the weights 300 to 900, and tabular digits (`tnum`).

To update a file, replace it with that of the new release, and its line in `SHA256SUMS` and in this
table, in one reviewed change.
