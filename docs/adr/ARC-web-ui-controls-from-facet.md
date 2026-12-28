# ARC-web-ui-controls-from-facet: The controls of the web UI come from facet, hivevm's design system, in its design Compact

- **Status:** 🟢 accepted
- **Date:** 2026-12-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/web/`, `crates/brood-api/build.rs`, every control of the web UI

## Context

On 2026-12-28 the maintainer decided that hivevm/facet is to become the design system of several
hivevm projects, Brood's web UI among them. facet is a library of web components in Lit 3, each
with interchangeable designs; its design Compact is meant for dense interfaces used with a mouse.
No goal of the specification asks for it: the reason lies beyond Brood, in one look and one set of
controls for hivevm's projects, kept in one place.

Until now, the web UI drew its own controls. `docs/CONVENTIONS.md` gave each choice the page's
own look: a switch as `role="switch"`, few options side by side by `data-segments`, and any other
choice a `<select>` that `pick.js` shows as a menu. Each new control was styled anew.

The web UI is plain HTML, CSS, and JavaScript modules, embedded in `brood` and served without a
build step and without Node.js (API-ui-through-local-http-api §6). facet's npm packages import by
bare specifier, which a bundler or an import map resolves; its releases also carry, per design, a
self-contained browser bundle with Lit inside, with checksums, and with the design's typeface
(facet's ADR 022). The maintainer recorded what Brood needed of facet in the backlog entry on facet,
and chose there:

- The typeface, the type sizes, the radii, and the density belong to a design, and a project
  does not change them; a project chooses only a theme's colours.
- Nothing of facet loads a file from another host.
- Where Brood's look differs, the difference goes to facet as a proposal, not as a setting for
  Brood; small deviations from today's look are acceptable.
- Every part of the page takes facet's component where facet has one, the sidebar and the chat
  included. What facet has no component for stays Brood's own, in the colours of facet's theme.
- Brood takes facet up in a pilot with the settings dialog, then control by control.

The pilot rebuilt the settings dialog on facet v0.1.0-rc.1 and found five gaps, which facet closed
in v0.1.0-rc.2 (its issues #22 to #26, ADRs 026 to 029). The page tests pass on it and on
v0.1.0, facet's first release that is no pre-release. Screenshots of each section on
v0.1.0-rc.4, before and after, showed the differences the maintainer accepted.

## Decision

We will build the controls of the web UI from facet's design Compact, vendored as a release's
browser bundle.

1. **Controls.** A control of the web UI must be a component of facet, where facet has one for it.
   - A control is what a user operates.
   - Buttons, icon buttons, switches, checkboxes, fields, selects, segmented buttons, menus, the
     entries of a list to open, and breadcrumbs are controls.
   - This holds in every part of the page, the sidebar and the chat included.
   - A part or control facet has no component for stays Brood's own, such as the terminal or
     markdown. A control of facet's kind inside such a part is facet's.
   - Where Brood needs of facet what it lacks, that goes to facet as an issue, worded for facet as a
     whole.
2. **Delivery.** Brood vendors facet's browser bundle of the design Compact, unchanged, from a
   release of facet that is no pre-release.
   - The folder `crates/brood-api/web/vendor/facet/` holds the bundle as its archive unpacks.
   - The bundle's own `SHA256SUMS` records every other file of it, and a test checks them.
   - `crates/brood-api/build.rs` embeds each script, style sheet, and typeface file that this
     `SHA256SUMS` lists.
   - An update replaces the whole folder with the bundle of another release, in one reviewed
     change.
   - Nobody may edit a file of the folder.
3. **Design.** The look of a component is facet's.
   - Brood must not change the typeface, the type sizes, the radii, or the density of a component
     of facet.
   - Brood may choose the colours of facet's theme, for every component at once.
   - Brood may set where a component stands and how wide it is.
   - Brood may style its own content inside a component, such as an icon in a slot or a part.
   - A look Brood needs and facet lacks goes to facet as an issue, not into Brood's style sheet.
   - A part that stays Brood's own takes the colour roles of facet's theme.
4. **Moving.** A control the page draws itself moves to facet once facet has a component for it.
   - A change must not add a control the page draws itself where facet has a component for it.

**Out of scope:**

- which of Brood's own parts facet gains a component for, and when;
- whether Brood chooses colours of its own for facet's theme, which it does not today;
- facet's npm packages and a build step, which API-ui-through-local-http-api §6 excludes;
- the other designs of facet.

## Latitude

None.

## Alternatives considered

- **The page's own controls, as before** — no dependency and no download, but each control is
  styled and made accessible anew, in Brood alone, and another hivevm project starts from
  nothing.
- **facet's npm package, with a bundler or an import map** — one copy of Lit shared with the page,
  but a bundler needs Node.js and a build step, which API-ui-through-local-http-api §6 excludes. An
  import map leaves Brood to vendor facet's sources and Lit apart, and to keep their versions in
  step by hand.
- **A component library outside hivevm, such as Material Web or Web Awesome** — its look and its
  decisions are another project's, and a gap Brood finds waits on that project. hivevm wants one
  design system of its own, whose gaps its projects can close.
- **facet's components copied into Brood and changed there** — free of facet's pace, but the copy
  drifts, and no other project gains from Brood's changes.
- **Only the settings dialog on facet** — the smallest step, but the page then keeps two sets of
  controls for good, and each new control asks the question again.

## Sources / Prior art

- facet, its README and its ADRs 019 to 036, at tag v0.1.0 —
  <https://github.com/hivevm/facet>.
- facet's ADR 022, the browser bundle and the typeface, and ADR 027, the name and the
  description from the page.
- Lit, the base of facet's components — <https://lit.dev/>.
- The pilot: the settings dialog on facet v0.1.0-rc.1 and v0.1.0-rc.2, its page tests, and
  screenshots of each section before and after, on the branch `feat/facet-design-system`.
- Form-associated custom elements and ARIA element reflection, which facet's fields rely on —
  <https://html.spec.whatwg.org/multipage/custom-elements.html#form-associated-custom-elements>.

## Consequences

- Positive: a control is made and made accessible once, in facet, for every hivevm project.
- Positive: Brood's style sheet shrinks as controls move, and `pick.js` goes.
- Quality goals: none of Q-1 to Q-6 moves. facet is embedded in `brood` on the host and runs in
  the user's browser; nothing of it reaches the Brood Server (Q-5) or a Workspace (Q-1).
- Negative / trade-offs: the binary carries about 0.8 MB more, and the page loads Lit.
- Negative / trade-offs: facet's code runs in the page with its token, as xterm's does. A release
  must then be read before Brood vendors it, since its checksums show only that the folder is the
  bundle as it unpacked.
- Negative / trade-offs: while controls move one by one, the page shows two looks: facet's
  controls beside Brood's own parts, in facet's colours. The page takes facet's typeface, Inter,
  as a whole.
- Negative / trade-offs: a gap of facet waits for a release of facet, and a test of the page
  waits for facet's update of a component.
- Negative / trade-offs: Compact sets a field's label above it, which makes a form longer than a
  row with the label beside it.
- Follow-ups: the moving of the composer's text area (facet's #44) and the chat's menus (#41),
  once facet has what they need.
- Follow-ups: the moving of the headings beside a preview to facet's entry list, once a list of
  facet can be one stop of the Tab key.
- Follow-ups: facet's #39, a navigation of sections with icons, is withdrawn or taken up. The
  sections of the settings are an entry list with an icon in each entry's title until then.
- Follow-ups: a check with screen readers, which facet keeps as an issue of its own.

## Enforcement

These tests cite this ADR with a `Verifies:` marker:

- `crates/brood-api/tests/page/mod.rs`,
  `the_controls_of_the_web_ui_move_to_facet_and_none_is_added_of_its_own`, counts the controls
  the page draws itself against the constant `OWN_CONTROLS`. A control added of the page's own
  fails it, unless the same change removes another or raises the constant. One moved to facet
  fails it until the constant is lowered (clauses 1 and 4).
- `crates/brood-api/tests/page/mod.rs`, `the_colours_are_a_preset_of_facet_kept_in_the_browser`,
  checks that the choice of colours is facet's baseline or a preset of its `themes.css`, set on the
  root and kept in the browser. It checks too that the scheme chosen holds under it (clause 3).
- `crates/brood-api/tests/api.rs`, `the_vendored_files_match_their_recorded_checksums` and
  `the_served_files_are_the_vendored_releases`, check each file of the bundle against its
  `SHA256SUMS` and that `brood serve` serves what a page loads of it (clause 2).

**Not mechanically decidable:** that Brood changes nothing of a component's look, and that a part it
keeps takes facet's colour roles (clause 3). The count reads the page once the fixture's Workspaces
are listed, and only `button`, `input`, `select`, `textarea`, and `role="switch"`. So it misses a
control that a script makes later or that another element or role makes (clauses 1 and 4). A fixture
with other Workspaces changes it. It also passes a change that raises `OWN_CONTROLS`, or one that
adds a control where it removes another (clause 4). The checksums show that the folder agrees with
its own `SHA256SUMS`, not that both are a release that is no pre-release, unchanged (clause 2). The
review of each change to the web UI checks these.
