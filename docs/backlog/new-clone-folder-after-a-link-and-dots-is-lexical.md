# A new clone folder with `..` after a link is named as written

**Observed:** on 2026-12-24, in the second review of `fix/0.10.1`. Since 0.10.1 `host_parent`
resolves a folder of `into` that exists physically and names a folder that does not exist yet
by `claude::resolved`: its `..` dropped as written, then its deepest folder that exists resolved,
and the rest as written. In 0.10.0 a clone made the folder first and resolved it then, so a
`..` after a link led where the system follows it. Example: `~/x` links to `/data/x`, and
`--into ~/x/../new` clones into `~/new/<repo>`, where 0.10.0 cloned into `/data/new/<repo>`. Once
`/data/new` exists, the same `--into` leads there again. The preview and the start agree.

**Where:** `host_parent` in `crates/brood-core/src/git.rs`, with `resolved` in
`crates/brood-core/src/claude.rs`.

Drafted: 2026-12-24
