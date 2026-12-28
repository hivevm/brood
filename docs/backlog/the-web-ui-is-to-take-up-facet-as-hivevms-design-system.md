# The web UI is to take up facet as the shared design system of hivevm

**Observed:** on 2026-12-28, the maintainer decided that hivevm/facet is to become the design
system of several hivevm projects, Brood's web UI among them. facet is a library of web
components in Lit 3, each with interchangeable designs; its design Compact is for dense
interfaces. Compact already shares Brood's `light-dark()` colour scheme, warm neutrals, and the
blue accent #2f7de1. For Brood, it lacks:

- a delivery without a build step, which
  [API-ui-through-local-http-api §6](../adr/API-ui-through-local-http-api.md) requires: one ES
  module per design with Lit inside, and tagged releases with checksums;
- its own typeface: each design names one, Compact Inter, but ships no font file;
- menus with submenus, checkable items, and icons;
- an icon button that toggles.

The sidebar, the chat, the composer, markdown, the code block, and the terminal stay Brood's own
until a second project needs them.

**Decided:** on 2026-12-28 the maintainer chose:

- The typeface, the type sizes, the radii, and the density are part of a design, and a project
  does not change them; a project chooses only a theme's colours. The components of facet in
  Brood take Compact's. Brood keeps Hanken Grotesk for the chat and its own components.
- Each design ships its typeface under a licence that allows it, and nothing of facet loads a
  file from another host: all of it can be hosted locally.
- Where Brood's look differs from Compact today, such as its terracotta accent, the difference
  goes to facet as a proposal for Compact's own defaults, not as a setting for Brood. Small
  deviations from today's look are acceptable.
- Until facet works with NUC, Brood's needs reach facet as issues in its repository, worded as
  general requirements and not as Brood's. Each issue is drafted with the maintainer and posted
  only once they approve it.
- Lit comes inside facet's browser bundle; facet's npm packages keep it outside, so that a
  project shares one copy with facet.
- Brood takes facet up once a release of facet meets these needs: first in a pilot with the
  settings dialog, with screenshots of the page tests before and after, then control by control.

**State:** this entry holds what is known, and changes as the work goes on.

- Issues in hivevm/facet:
  - #9, a self-contained browser bundle for pages without a bundler, posted on 2026-12-28, with
    a comment that each design ships its typeface and that nothing of facet refers to a file
    elsewhere.
  - #10, a proposal for Compact's defaults, posted on 2026-12-28: a terracotta baseline theme,
    three stepped surfaces lighter in dark, and, as questions, a neutral filled button and a
    fully rounded status pill. Where Compact is better today, as in contrast and the focus ring,
    nothing was proposed.
  - #11, menus with submenus, checkable items, and icons, and #12, an icon button with a toggle
    state, posted on 2026-12-28 as proposals for facet as a whole, not for Compact alone; where
    each belongs, as a component or a variant, is for facet to decide.
  - Next: answers from facet, and a release of facet that meets them.
- Dropped: tokens for the typeface, the type sizes, the radii, and the density, and a second
  accent with status colours, since these belong to the design.
- facet: no release yet; read at commit 652a98b on 2026-12-28.

**Where:** `crates/brood-api/web/`;
[API-ui-through-local-http-api §6](../adr/API-ui-through-local-http-api.md); `docs/CONVENTIONS.md`,
the rule on a choice's own look.

Drafted: 2026-12-28
