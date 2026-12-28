// Markdown as Claude Code writes it, turned into DOM nodes: headings, paragraphs, emphasis, code
// spans and fenced blocks, lists, block quotes, tables, rules, and links. It builds nodes and
// sets their text, and never parses HTML, so that no answer can put markup or script on the page.
// A link opens only where its address is http, https, or mailto. One to a file keeps
// its address in `data-file`, and so does a code span that reads as a path; the page that shows the
// text says what a click on it does. Where the page names the repository on GitHub, `#12`,
// `owner/repo#12`, and the hash of a commit are links to GitHub. An image is a link to it. Nobody
// vetted the text, which may be a whole file, so no pattern here may take long on an odd line.

const FENCE = /^\s{0,3}(`{3,}|~{3,})\s*([\w+#.-]*)/;
// Whether `line` closes a fence opened by `marker`: the same character, at least as many, alone.
const closes = (line, marker) => new RegExp(`^\\s{0,3}${marker[0]}{${marker.length},}\\s*$`).test(line);
const HEADING = /^\s{0,3}(#{1,6})\s+([^]*)$/;
const RULE = /^\s{0,3}([-*_])(\s*\1){2,}\s*$/;
const QUOTE = /^\s{0,3}>\s?/;
const ITEM = /^(\s*)([-*+]|\d{1,9}[.)])\s+(.*)$/;
const DELIMITER = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;

function node(tag, props = {}, ...children) {
  const n = document.createElement(tag);
  Object.assign(n, props);
  n.append(...children);
  return n;
}

const indent = (line) => line.match(/^\s*/)[0].length;
// The text of a heading without the `#`s that may close it.
function headingText(text) {
  const trimmed = text.trimEnd();
  let end = trimmed.length;
  while (trimmed[end - 1] === "#") end -= 1;
  return end === 0 || /\s/.test(trimmed[end - 1]) ? trimmed.slice(0, end).trimEnd() : trimmed;
}

const blank = (line) => line.trim() === "";

function startsBlock(lines, i) {
  const line = lines[i];
  return FENCE.test(line) || HEADING.test(line) || RULE.test(line) || QUOTE.test(line)
    || ITEM.test(line) || isTable(lines, i);
}

function isTable(lines, i) {
  return lines[i].includes("|") && i + 1 < lines.length && lines[i + 1].includes("-")
    && DELIMITER.test(lines[i + 1]);
}

function cells(line) {
  let text = line.trim();
  if (text.startsWith("|")) text = text.slice(1);
  if (text.endsWith("|") && !text.endsWith("\\|")) text = text.slice(0, -1);
  return text.split(/(?<!\\)\|/).map((cell) => cell.trim().replaceAll("\\|", "|"));
}

// The address of the repository that the text rendered now speaks of, or null.
let repository = null;

// The blocks of `text`, as a fragment.
export function render(text, repo = null) {
  repository = repo;
  const fragment = document.createDocumentFragment();
  fragment.append(...blocks(text.replace(/\r\n?/g, "\n").split("\n")));
  return fragment;
}

// How deep quotes and lists nest before the rest is plain text: a browser cannot lay out thousands.
const DEEPEST = 50;

function blocks(lines, depth = 0) {
  if (depth > DEEPEST) return [node("p", { textContent: lines.join("\n") })];
  const out = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (blank(line)) {
      i += 1;
      continue;
    }
    const fence = line.match(FENCE);
    if (fence) {
      const body = [];
      i += 1;
      while (i < lines.length && !closes(lines[i], fence[1])) body.push(lines[i++]);
      i += 1;
      out.push(codeBlock(body.join("\n"), fence[2]));
      continue;
    }
    const heading = line.match(HEADING);
    if (heading) {
      out.push(node(`h${heading[1].length}`, {}, ...inline(headingText(heading[2]))));
      i += 1;
      continue;
    }
    if (RULE.test(line)) {
      out.push(node("hr"));
      i += 1;
      continue;
    }
    if (QUOTE.test(line)) {
      const body = [];
      while (i < lines.length && QUOTE.test(lines[i])) body.push(lines[i++].replace(QUOTE, ""));
      out.push(node("blockquote", {}, ...blocks(body, depth + 1)));
      continue;
    }
    if (ITEM.test(line)) {
      const [list, next] = listAt(lines, i, depth);
      out.push(list);
      i = next;
      continue;
    }
    if (isTable(lines, i)) {
      const [table, next] = tableAt(lines, i);
      out.push(table);
      i = next;
      continue;
    }
    // The spaces at the end of a line may mean a break.
    const body = [line.trimStart()];
    i += 1;
    while (i < lines.length && !blank(lines[i]) && !startsBlock(lines, i)) body.push(lines[i++].trimStart());
    out.push(node("p", {}, ...inline(body.join("\n"))));
  }
  return out;
}

function codeBlock(code, language) {
  // facet's button, which the page registers (ARC-web-ui-controls-from-facet).
  const copy = node("h5-button", { variant: "text", textContent: "Copy" });
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(code);
      copy.textContent = "Copied";
    } catch {
      copy.textContent = "Copy failed";
    }
    setTimeout(() => { copy.textContent = "Copy"; }, 1500);
  });
  const head = node("div", { className: "code-head" },
    node("span", { textContent: language || "" }), copy);
  return node("div", { className: "code" }, head,
    node("pre", {}, node("code", { textContent: code })));
}

// A list from line `start`, with the items of its indent and what is nested deeper in each.
function listAt(lines, start, depth) {
  const first = lines[start].match(ITEM);
  const base = first[1].length;
  const ordered = /\d/.test(first[2]);
  const list = node(ordered ? "ol" : "ul");
  if (ordered && parseInt(first[2], 10) !== 1) list.start = parseInt(first[2], 10);
  const items = [];
  // The marker of a fence open in the current item, whose lines all belong to it.
  let fence = null;
  let i = start;
  while (i < lines.length) {
    const line = lines[i];
    const item = line.match(ITEM);
    if (fence) {
      if (closes(line.trimStart(), fence)) fence = null;
      items[items.length - 1].push(line);
      i += 1;
    } else if (item && item[1].length === base && /\d/.test(item[2]) === ordered) {
      items.push([item[3]]);
      i += 1;
    } else if (blank(line)) {
      let j = i + 1;
      while (j < lines.length && blank(lines[j])) j += 1;
      if (j < lines.length && indent(lines[j]) > base) {
        items[items.length - 1].push("");
        i = j;
      } else if (j < lines.length && ITEM.test(lines[j]) && indent(lines[j]) === base) {
        i = j;
      } else {
        break;
      }
    } else if (indent(line) > base) {
      fence = line.trimStart().match(FENCE)?.[1] ?? null;
      items[items.length - 1].push(line);
      i += 1;
    } else if (!item && !startsBlock(lines, i)) {
      // A line that goes on the item's text without an indent.
      items[items.length - 1].push(line.trim());
      i += 1;
    } else {
      break;
    }
  }
  for (const [text, ...rest] of items) {
    const nested = rest.filter((l) => !blank(l));
    if (!nested.length) {
      list.append(node("li", {}, ...inline(text)));
      continue;
    }
    const cut = Math.min(...nested.map(indent));
    const body = [text, ...rest.map((l) => (blank(l) ? "" : l.slice(Math.min(cut, indent(l)))))];
    list.append(node("li", {}, ...blocks(body, depth + 1)));
  }
  return [list, i];
}

function tableAt(lines, start) {
  const head = cells(lines[start]);
  const align = cells(lines[start + 1]).map((c) => (c.startsWith(":") && c.endsWith(":")
    ? "center" : c.endsWith(":") ? "right" : ""));
  const row = (values, tag) => node("tr", {}, ...head.map((_, k) => {
    const cell = node(tag, {}, ...inline(values[k] ?? ""));
    if (align[k]) cell.style.textAlign = align[k];
    return cell;
  }));
  const body = node("tbody");
  let i = start + 2;
  while (i < lines.length && !blank(lines[i]) && lines[i].includes("|")) body.append(row(cells(lines[i++]), "td"));
  const table = node("table", {}, node("thead", {}, row(head, "th")), body);
  return [node("div", { className: "table" }, table), i];
}

// The address of a link or an image, whose parentheses come in pairs, and the title after it. No
// two alternatives here or below may read one text in two ways: that takes a time exponential in
// its length.
const ADDRESS = /\(\s*<?((?:\([^()\s>]*\)|[^()\s>])+)>?(?:\s+"[^"]*")?\s*\)/.source;

// Escaped characters first, then code spans, emphasis, struck text, links, and bare addresses; a
// line break inside a paragraph stays one. One that the text does not ask for, by two spaces before
// it, is `soft`, and has a space beside it for a page that hides it.
const INLINE = new RegExp([
  /\\([\\`*_{}[\]()#+\-.!|~>])/.source,
  /(`+)([^`]|[^`][\s\S]*?[^`])\2(?!`)/.source, // \2: the escape is group 1
  /\*\*(?=\S)([\s\S]*?\S)\*\*/.source,
  /__(?=\S)([\s\S]*?\S)__(?!\w)/.source,
  /~~(?=\S)([\s\S]*?\S)~~/.source,
  /\*(?=[^\s*])([\s\S]*?[^\s*])\*/.source,
  /(?<![\w])_(?=[^\s_])([\s\S]*?[^\s_])_(?!\w)/.source,
  // The text may hold an image, as a badge does.
  /\[((?:!\[[^[\]\n]*\]\([^()\n]*\)|[^\]\n])+)\]/.source + ADDRESS,
  /(https?:\/\/[^\s<>()]+[^\s<>().,;:!?'"\]])/.source,
  /!\[([^[\]\n]*)\]/.source + ADDRESS,
  // A name with a dot, but for `.js`, is rather a file's; six digits are rather a color.
  /(?<![\w/#&.-])([A-Za-z\d][\w-]*\/[\w-]+(?:\.js)?)?#([1-9]\d{0,4})(?![\w-])/.source,
  // Twelve digits are rather a container's id, and those after a `:` a digest.
  /(?<![\w/#.:-])((?=[\da-f]*[a-f])(?=[\da-f]*\d)(?![\da-f]{12}(?![\da-f]))[\da-f]{7,40})(?![\w/-]|\.\w)/.source,
].join("|"), "g");

// A code span that names a file: a path with a folder and an extension, and maybe a line.
const PATH = /^\.{0,2}\/?(?:[\p{L}\p{N}_@.+-]+\/)+[\p{L}\p{N}_@.+-]*\.[a-z]\w*(?::\d+(?:[:-]\d+)?)?$/iu;

// The hash of a commit, alone in a code span.
const COMMIT = /^(?=[\da-f]*[a-f])(?=[\da-f]*\d)(?![\da-f]{12}$)[\da-f]{7,40}$/;

// The longest text whose marks are read; a longer one, which no person writes, stays as it is.
const LONGEST = 10000;

// `linked` says that the text stands in a link, where a path is no link of its own.
function inline(text, linked = false) {
  if (text.length > LONGEST) return lineBreaks(text);
  const out = [];
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    if (m.index > last) out.push(...lineBreaks(text.slice(last, m.index)));
    last = m.index + m[0].length;
    if (m[1] !== undefined) {
      out.push(m[1]);
    } else if (m[2] !== undefined) {
      const code = m[3].replace(/^ (.+) $/, "$1");
      const span = node("code", { textContent: code });
      out.push(linked ? span
        : PATH.test(code) ? fileLink(code, [span])
          : repository && COMMIT.test(code) ? link(`${repository}/commit/${code}`, [span]) : span);
    } else if (m[4] !== undefined || m[5] !== undefined) {
      out.push(node("strong", {}, ...inline(m[4] ?? m[5], linked)));
    } else if (m[6] !== undefined) {
      out.push(node("del", {}, ...inline(m[6], linked)));
    } else if (m[7] !== undefined || m[8] !== undefined) {
      out.push(node("em", {}, ...inline(m[7] ?? m[8], linked)));
    } else if (m[9] !== undefined) {
      out.push(link(m[10], inline(m[9], true)));
    } else if (m[11] !== undefined) {
      out.push(linked ? m[11] : link(m[11], [m[11]]));
    } else if (m[15] !== undefined) {
      // GitHub leads from an issue's address to the pull request of that number.
      const repo = m[14] ? `https://github.com/${m[14]}` : repository;
      out.push(linked || !repository ? m[0] : link(`${repo}/issues/${m[15]}`, [m[0]]));
    } else if (m[16] !== undefined) {
      out.push(linked || !repository ? m[0] : link(`${repository}/commit/${m[16]}`, [m[0]]));
    } else {
      const name = m[12] || "image";
      out.push(linked ? name : link(m[13], [name]));
    }
  }
  if (last < text.length) out.push(...lineBreaks(text.slice(last)));
  return out;
}

function lineBreaks(text) {
  const parts = text.split("\n");
  return parts.flatMap((part, k) => (k
    ? [node("br", { className: parts[k - 1].endsWith("  ") ? "" : "soft" }), `\n${part}`] : [part]));
}

function link(href, children) {
  if (/^(https?:|mailto:)/i.test(href)) {
    return node("a", { href, target: "_blank", rel: "noopener noreferrer" }, ...children);
  }
  // Another scheme opens nothing; `Cargo.toml:12` has none, but a line.
  if (/^[a-z][a-z0-9+.-]*:(?!\d)/i.test(href)) return node("span", {}, ...children);
  return fileLink(href, children);
}

function fileLink(address, children) {
  // A link and not a button, so that its text can be selected and copied.
  const a = node("a", { href: "#", className: "file-link", title: address }, ...children);
  a.dataset.file = address;
  return a;
}
