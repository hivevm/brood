# facet 0.1.0-rc.5, compact design, for the browser

ES modules that a browser loads as they are, with Lit included. See "Without a bundler" in the README of facet.

```html
<link rel="stylesheet" href="theme.css">
<script type="module" src="facet.js"></script>
```

`themes.css` has the presets of the design: `blue`, `slate`, `forest`, `violet`, `cobalt`. Load it after `theme.css` and choose
one with an attribute on the root, `<html data-h5-theme="blue">`; without it, `theme.css` applies. The page can change it at any time.

`facet.js` registers every component, `<name>.js` one of them, for example `select.js`. Do not load this bundle and the npm package
on the same page: both register the same tags. `SHA256SUMS` has the checksum of every file: `sha256sum -c SHA256SUMS`.

Licences: facet in `LICENSE` and `NOTICE`, Lit in `licenses/`, the typeface in `fonts/`.
