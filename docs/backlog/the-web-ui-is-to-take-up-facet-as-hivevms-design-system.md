# The web UI is to take up facet as the shared design system of hivevm

**Observed:** on 2026-12-28, the maintainer decided that hivevm/facet is to become the design
system of several hivevm projects, Brood's web UI among them. facet is a library of web
components in Lit 3, each with interchangeable designs; its design Compact is for dense
interfaces. Compact already shares Brood's `light-dark()` colour scheme, warm neutrals, and the
blue accent #2f7de1. For Brood, it lacks:

- a delivery without a build step, which
  [API-ui-through-local-http-api §6](../adr/API-ui-through-local-http-api.md) requires: one ES
  module per design with Lit inside, and tagged releases with checksums; done by facet's
  ADR 022;
- its own typeface: each design names one, Compact Inter, but ships no font file; done by facet's
  ADR 022;
- menus with submenus, checkable items, and icons: done by facet's ADR 020; a submenu that
  opens on hover, as Brood's do today, is done by facet's ADR 024;
- an icon button that toggles: done by facet's ADR 019.

On 2026-12-28 the maintainer widened the move to every part of the page, the sidebar and the chat
included: what facet has a component for takes it, and what facet lacks stays Brood's own, in the
colours of facet's theme.

**Decided:** on 2026-12-28 the maintainer chose:

- The typeface, the type sizes, the radii, and the density are part of a design, and a project
  does not change them; a project chooses only a theme's colours. The components of facet in
  Brood take Compact's, and so does the whole page: on 2026-12-28 Inter, facet's typeface,
  replaced Hanken Grotesk.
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
    state, posted on 2026-12-28 as proposals for facet as a whole, not for Compact alone.
  - #12 closed on 2026-12-28 by facet's PR #13 and ADR 019. It differs from the issue with
    reason: `toggle` makes the icon button a toggle and `pressed` says whether it is on, since a
    boolean attribute cannot hold three states. In Compact, a toggle that is on is filled in the
    accent.
  - #11 closed on 2026-12-28 by facet's PR #14 and ADR 020: a submenu is an `<h5-menu label>`
    inside the menu, a checkable group is an `<optgroup data-check>` with `<option selected>`, an
    icon lies inside its `<option>`, and `data-supporting` gives a second line. A comment of the
    same day proposes that a submenu open on hover after a short delay, the question ADR 020
    leaves open.
  - facet's PR #20 answers the rest in four commits, open as read on 2026-12-28. It replaces
    PRs #16 to #19, closed unmerged:
    - ADR 021 answers #10. Compact's baseline becomes terracotta, the blue a preset. Three
      surfaces: `sunken`, `surface`, and `container`, at tones 11, 15, and 20 in dark. The
      `tonal` button becomes Compact's neutral filled one. The status pill moves to #15.
    - ADR 022 answers #9 and its comment. One browser bundle per design, Lit inside in its
      production build, with checksums, released as an archive by a workflow on a tag
      `v<version>`. Each design ships its typeface as variable woff2 under the OFL 1.1. A test
      checks that nothing loads from another host. Two comments on PR #17 of the same day were
      taken up:
      - Carbon takes IBM's own split files from `@ibm/plex-sans-variable` unchanged, so the
        Reserved Font Name "Plex" raises no question; the package's telemetry install script
        does not run.
      - Hanken Grotesk, Brood's face, was tried for Compact in a headless Chromium and lost to
        Inter: a lower x-height reads smaller at Compact's sizes, and it lacks basic Cyrillic
        and Greek. Compact keeps Inter, and ADR 022 records the trial.
    - ADR 023 answers #15, split from #10: `<h5-tag tone>`, a rounded label with a dot, not a
      control, and roles for success and warning in every design.
    - ADR 024 answers the comment on #11: a submenu shows after 150 ms on its item, and a
      pointer on its way into the submenu does not close it.
  - facet now checks in a headless Chromium. Only the typeface trial was seen there; the tag,
    the hover of submenus, and Compact's surfaces as a whole were not. Brood's page tests would
    see them in the pilot.
  - #20 merged on 2026-12-28, and facet released v0.1.0-rc.1, a pre-release, the same day.
  - The pilot with the settings dialog on v0.1.0-rc.1, 2026-12-28: the bundle of Compact is
    vendored unchanged under `crates/brood-api/web/vendor/facet/`, and `build.rs` embeds what a
    page loads from it. The dialog's switches, fields, choices, and buttons are facet's; its frame,
    its sections, and its texts stay Brood's. The page tests pass, and screenshots of each section,
    light and dark, before and after, were compared. Found on the way, and posted on 2026-12-28 as
    issues in facet, worded for facet as a whole:
    - #22: a text field has no `placeholder`, `pattern`, `readonly`, `spellcheck`, or
      `autocapitalize`; the pilot moved the hints to `supporting`, checks the pattern itself, and
      disables the field in place of read-only.
    - #23: a field takes no name from `aria-label`, though facet's README names it: its label
      always stands above it, so each text, number, and select field of the settings changed
      from a row to a label above the field.
    - #24: a segment of the segmented button shows text alone, so the theme's three icons became
      words.
    - #25: a field checks its value only after its update, so a script that sets a value and submits
      the form at once is refused.
    - #26, posted on 2026-12-28 after the review of the pilot: a control whose focus lies in its
      shadow root takes no `aria-describedby` of the page, so the note why a choice is disabled
      no longer describes the segmented buttons and the select of the settings.
  - #22 to #26 closed on 2026-12-28 by facet's PR #27 and ADRs 026 to 029, released as
    v0.1.0-rc.2 the same day:
    - ADR 026: a form takes a value and its validity as soon as a script sets them.
    - ADR 027: `aria-label`, `aria-labelledby`, `aria-describedby`, and `aria-description` on the
      element reach the control in its shadow root; a visible `label` goes first.
    - ADR 028: `readonly` and the input hints reach a typed field, and `pattern` with `title` the
      text field. No `placeholder`, by reason: an example belongs in the supporting text.
    - ADR 029: an icon inside an `<option>` is its segment's icon; one alone is named by the
      option's `label`.
    - facet opened #28, a tooltip for parts such as icon-only segments, #29, whether the
      segmented button takes a supporting text, and #30, a check with screen readers.
  - The pilot moved to v0.1.0-rc.2 on 2026-12-28 and dropped what it did in place of the gaps:
    the name of a git profile is checked by `pattern`, an edited one is read-only, the fields of
    paths, URLs, addresses, keys, and the git profile's name take no spell check, the theme's
    segments are icons again, and the note why a choice is disabled describes it again.
  - ARC-web-ui-controls-from-facet, proposed on 2026-12-28, decides facet for every control of
    the web UI; the maintainer accepts it once Brood vendors a release of facet that is no
    pre-release. A page test counts the controls the page still draws itself: 56 on that day.
  - The page took facet's surfaces, text, and lines on 2026-12-28, so it no longer stands grey
    around facet's components; its accents and type followed later the same day.
  - #33, posted on 2026-12-28: each design's bundle carries its presets of colour, selectable by
    the page, and Compact gains a preset of the colours Brood's page used before it took up
    facet, so that the settings can offer a choice of colours beside the scheme.
  - #33 and #28 closed on 2026-12-28 by facet's ADRs 032 and 031, released as v0.1.0-rc.3 the
    same day: each bundle carries its presets in `themes.css`, chosen by `data-h5-theme` on the
    root, and Compact gained Cobalt, the blue and the nearly untinted greys of Brood's former page;
    an icon-only segment shows its name as facet's tooltip, on keyboard focus too.
  - Brood moved to v0.1.0-rc.3 the same day, and the settings' *Appearance* offers the colours:
    facet's baseline, Terracotta, or one of its presets, kept in the browser.
  - #37, posted on 2026-12-28: in light, Compact's `container` is white in every preset, so a
    dialog does not follow the colours chosen. Closed the same day by facet's PR #38, released as
    v0.1.0-rc.4: in light, the three surfaces moved down a tone each, `container` to neutral 99,
    which keeps the tint of the preset. Brood moved to v0.1.0-rc.4 the same day.
  - The dialogs moved to facet on 2026-12-28, and so did the menus of the sidebar and of a
    Workspace, the preview's controls, the states as tags, the progress of Claude Code at work,
    and the chat's buttons. The same day the Workspace's tabs became `h5-tabs`, and the buttons of
    a container, of a locked Workspace, of *Run*, of the storage, and of the Sessions facet's. The
    start form followed the same day: its fields, switches, select, and buttons are facet's, and
    `pick.js` is gone, and the field of an answer of one's own to a question is `h5-field-text`.
    Every control on the page outside the parts below is facet's; 16 of the page's own are left,
    each in a part the list below names.
  - #42 and #43 closed on 2026-12-28 by facet's PR #45, released as v0.1.0-rc.5: a tone for an
    action that destroys, `h5-button` that toggles, and a filled icon button in Compact. Brood
    moved to v0.1.0-rc.5 the same day. A container's Remove and the Workspace's take the tone, the
    composer's send is a filled `h5-icon-button`, and Remote is a toggle `h5-button`. A stop
    destroys nothing and takes no tone; the Stop of *Run* keeps its red icon. 14 of the page's own
    controls are left.
  - #47 and #48 closed on 2026-12-28 by facet's ADR 036, released in v0.1.0-rc.6:
    `h5-entry-list`, a list of entries to open with a tag, a second line, figures, and actions,
    and `h5-breadcrumbs`. Taking up rc.6 found three gaps, posted the same day: #51, a folded
    path that still overflows its row; #52, a group of entries that folds, with a count; #53, the
    levels of the headings of a document and the place read now. All three closed in
    v0.1.0-rc.7 the same day.
  - facet released v0.1.0, its first release that is no pre-release, on 2026-12-28. It is rc.7
    with a new version and new names of its chunks. Brood moved to it the same day. The lists of
    the sidebar, of *Run*, of *Files*, of the folder chooser, and the sections of the settings
    became `h5-entry-list`, and the paths of folders `h5-breadcrumbs`. A Compose project is a
    group that folds, its count beside its name, and its fold is kept as before. The sections of
    the settings, asked of facet as #39, are an entry list with an icon before each name; #39
    closed later that day, the entry list covering it but for the icon, asked as #57. The
    containers that use a volume or a network are entries that open their container, and Brood's
    own among them are named beneath. 5 of the page's own controls are left.
  - facet released v0.2.0-rc.1, a pre-release, with #55, #56, and #57 closed. Brood took it up on
    2026-12-31 on a branch of its own; since
    [ARC-web-ui-controls-from-facet §2](../adr/ARC-web-ui-controls-from-facet.md) bars a
    pre-release, the maintainer chose to wait for facet's v0.2.0, not to supersede the ADR.
    facet released v0.2.0 on 2027-01-01; it gathers rc.1 and rc.2 and changed only its checks
    since rc.2. The branch vendors it in place of rc.1. The sections of the settings show
    their icons in the entry's slot for one (#57). The headings beside a preview are an
    `h5-entry-list` with `roving`, each heading an entry at its level, the one read now
    `current="location"`, which Tab reaches alone (#56). Its rail of strokes stays the page's
    own: no control, it shows where the reader is, and facet's list opens over it under the
    pointer or the focus.
- Brood's own, as read in v0.1.0 on 2026-12-28 and in v0.2.0 on 2027-01-01: the parts facet
  has no component for. Each takes facet's colour roles, and each moves once facet gains a
  component for it. On 2026-12-28 the
  maintainer decided which of those still without an issue go to facet: the lists of entries to
  open and the path of folders, both now facet's. The others need none.
  - The rail of strokes beside a preview: one for each heading, the one read now in the accent,
    and many sharing the height there is, which facet's entries at Compact's density do not. It
    is no control; facet's list of the headings opens over it.
  - The Sessions beside a Workspace: each a command with its tools, and nothing to open by its
    name. Its tools are facet's icon buttons.
  - Sections that fold with a heading and a count: the sidebar's `<details>`.
  - Meters of CPU, memory, and disk. `h5-progress` shows how much of a task is done, not a level.
  - The composer: a text area that grows, and the commands offered under it as one types `/`.
    `h5-area-text` grew too, but in v0.1.0 showed no text where it is empty, which the composer
    needs for the prompt Claude Code suggests and Tab takes (facet's ADR 028 rules out a
    placeholder). Its list of commands points at the active one with `aria-activedescendant`,
    which cannot reach an input in facet's shadow root. Asked of facet as issue #44, posted on
    2026-12-28, closed in v0.2.0 by `suggestion` and `completions`; the move is open.
  - The chat's menus of the model, the effort, the mode, and the conversations: a digit chooses,
    an item shows a value at its end, and lines say a state, none of which `h5-menu` had in
    v0.1.0. Asked of facet as issue #41, posted on 2026-12-28, closed in v0.2.0 by shortcuts,
    end texts, and lines; the move is open.
  - The files attached to a prompt, each with its picture or its name and a way to leave it out.
    `h5-chip` shows no picture.
  - The dot of a Session, a state without a word, beside its command.
  - A question of Claude Code: rows with a letter, a row for an answer of one's own, and pages.
    `h5-area-radio` and `h5-area-checkbox` have neither.
  - The chat: its messages, the steps of tools that fold, the pictures to open, markdown, and the
    code block.
  - The terminal, and the logs and outputs as text.
- Dropped: tokens for the typeface, the type sizes, the radii, and the density, and a second
  accent with status colours, since these belong to the design.
- facet: v0.1.0, its first release that is no pre-release, of 2026-12-28; v0.2.0, of
  2027-01-01.

**Where:** `crates/brood-api/web/`;
[API-ui-through-local-http-api §6](../adr/API-ui-through-local-http-api.md); `docs/CONVENTIONS.md`,
the rule *A choice in the web UI is facet's*;
[ARC-web-ui-controls-from-facet](../adr/ARC-web-ui-controls-from-facet.md).

Drafted: 2026-12-28
