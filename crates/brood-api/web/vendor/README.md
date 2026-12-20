# Vendored files of the web UI

Files of pinned releases, unchanged, each checked against `SHA256SUMS` by a test of `brood-api`
([API-ui-through-local-http-api §6](../../../../docs/adr/API-ui-through-local-http-api.md)).

| File | Package | Version | From |
|------|---------|---------|------|
| `xterm.mjs`, `xterm.css` | `@xterm/xterm` | 6.0.0 | <https://registry.npmjs.org/@xterm/xterm/-/xterm-6.0.0.tgz>, `lib/xterm.mjs` and `css/xterm.css` |
| `addon-fit.mjs` | `@xterm/addon-fit` | 0.11.0 | <https://registry.npmjs.org/@xterm/addon-fit/-/addon-fit-0.11.0.tgz>, `lib/addon-fit.mjs` |
| `hanken-grotesk-*.woff2` | `@fontsource-variable/hanken-grotesk` | 5.3.1 | <https://registry.npmjs.org/@fontsource-variable/hanken-grotesk/-/hanken-grotesk-5.3.1.tgz>, the same names in `files/` |

The scripts are MIT-licensed; their licenses are `LICENSE-xterm` and `LICENSE-addon-fit`. The font
Hanken Grotesk is under the SIL Open Font License 1.1, in `LICENSE-hanken-grotesk`. Its parts for
Cyrillic and Vietnamese are left out, so such letters show in the system's font.

To update a file, replace it with that of the new release, and its line in `SHA256SUMS` and in this
table, in one reviewed change.
