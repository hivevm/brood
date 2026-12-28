# The web UI is to take up facet as the shared design system of hivevm

**Observed:** on 2026-12-28, the maintainer decided that hivevm/facet is to become the design
system of several hivevm projects, Brood's web UI among them. facet is a library of web
components in Lit 3, each with interchangeable designs; its design Compact is for dense
interfaces. Compact already shares Brood's `light-dark()` colour scheme, warm neutrals, and the
blue accent #2f7de1. For Brood, it lacks:

- a delivery without a build step, which
  [API-ui-through-local-http-api §6](../adr/API-ui-through-local-http-api.md) requires: one ES
  module per design with Lit inside, and tagged releases with checksums;
- tokens for the typeface, the type sizes, the radii, and the density, which Compact holds as
  fixed sizes in each component;
- colour roles for a second accent and for status;
- menus with submenus, checkable items, and icons;
- an icon button that toggles.

The sidebar, the chat, the composer, markdown, the code block, and the terminal stay Brood's own
until a second project needs them. Small deviations from today's look are acceptable.

**Decided:** on 2026-12-28 the maintainer chose:

- Until facet works with NUC, Brood's needs reach facet as issues in its repository, worded as
  general requirements and not as Brood's. Each issue is drafted with the maintainer and posted
  only once they approve it.
- Lit comes inside facet's module.
- Brood takes facet up once a release of facet meets these needs: first in a pilot with the
  settings dialog, with screenshots of the page tests before and after, then control by control.

**State:** this entry holds what is known, and changes as the work goes on.

- Issues in hivevm/facet: #9, a self-contained browser bundle for pages without a bundler,
  posted on 2026-12-28. Lit stays outside facet's npm packages, so that a project shares one copy
  with facet; the bundle carries it, and so has no runtime dependency.
- facet: no release yet; read at commit 652a98b on 2026-12-28.

**Where:** `crates/brood-api/web/`;
[API-ui-through-local-http-api §6](../adr/API-ui-through-local-http-api.md); `docs/CONVENTIONS.md`,
the rule on a choice's own look.

Drafted: 2026-12-28
