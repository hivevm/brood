// The conversations with Claude Code of a Workspace's folder, and what their transcripts say
// (API-conversations-listed-by-transcript). Claude Code's format is internal and changes between
// its versions, so a line this page does not know is skipped (§6). Nothing of it is stored (§5).

import { aboutOf, imagesOf, inputText, isTool, resultText, sentBy } from "/tools.js";

const at = (workspace) => `/api/v1/workspaces/${encodeURIComponent(workspace)}/conversations`;

async function answer(url) {
  const response = await fetch(url);
  const body = await response.json();
  if (!response.ok) {
    throw Object.assign(new Error(body.error ?? `refused with ${response.status}`), { status: response.status });
  }
  return body;
}

// The conversations, the latest first, and in `unknown` why nobody knows which of them run.
export const list = (workspace) => answer(at(workspace));

function parsed(lines) {
  return lines.split("\n").flatMap((line) => {
    try {
      const value = line ? JSON.parse(line) : null;
      return value && typeof value === "object" ? [value] : [];
    } catch {
      return [];
    }
  });
}

// What Claude Code or an editor puts into a user's message beside what the user wrote. A
// notification is one only as the whole text: before more text, the user pasted it.
const ADDED = /^\s*(?:<(system-reminder|local-command-\w+|bash-\w+|ide_\w+)\b|<task-notification>[\s\S]*<\/task-notification>\s*$)/;

// What stands in `text` from the first `open` to the first `close` after it, or to the last one;
// null without both.
function within(text, open, close, toLast = false) {
  const start = text.indexOf(open) + open.length;
  const end = toLast ? text.lastIndexOf(close) : text.indexOf(close, start);
  return start >= open.length && end >= start ? text.slice(start, end).trim() : null;
}

// What an agent, a command in the background, or another session of Claude Code told this one,
// which comes as a user's message: what it is `about`, its `text`, and whether it `failed`. Null
// for what the user wrote. Where Claude Code does not say whose a text is, the user may have pasted
// a report and asked about it, so there it must hold nothing else.
function reportOf(text, origin) {
  const isMarked = ["peer", "task-notification"].includes(origin?.kind);
  if (origin?.kind && !isMarked) return null;
  if (/^\s*<task-notification>/.test(text)) {
    if (!isMarked && !text.trimEnd().endsWith("</task-notification>")) return null;
    const result = within(text, "<result>", "</result>", true) ?? within(text, "<event>", "</event>", true) ?? "";
    // The report itself is a message of its own then.
    const isElsewhere = result.startsWith("This agent's report was delivered to you as a message");
    return {
      about: within(text, "<summary>", "</summary>") || "A task in the background ended",
      text: isElsewhere ? "" : result,
      failed: text.includes("<status>failed</status>"),
    };
  }
  const sent = /^\s*(?:Another Claude session sent a message:\s*)?<(agent|cross-session)-message\b[^>]*>([\s\S]*)<\/\1-message>([\s\S]*)$/.exec(text);
  // After it stands at most a note to Claude, of one paragraph.
  if (!sent || !(isMarked || /^(?:(?:That "other Claude session" is|This came from another Claude session)[^\n]*)?$/.test(sent[3].trim()))) return null;
  // One more note stands before the report of an agent, which is indented.
  const report = /^\s*(?:<artifact-content[^>]*>\s*)?\[Subagent hand-back\][^\n]*\n([\s\S]*)$/.exec(sent[2]);
  return {
    about: report ? "Report of an agent" : sent[1] === "agent" ? "Message of an agent" : "Message of another session",
    text: (report ? report[1].replace(/^ {2}/gm, "") : sent[2]).trim(),
    failed: false,
  };
}

// A prompt that came while Claude Code worked stands in the transcript as an attachment, with the
// `uuid` its output gives it. This makes it the line of a user's message.
function unqueued(line) {
  const queued = line.type === "attachment" && line.attachment?.type === "queued_command" ? line.attachment : null;
  if (!queued) return line;
  const { prompt: content, origin, source_uuid: uuid = line.uuid } = queued;
  return { type: "user", message: { content }, origin, uuid, timestamp: line.timestamp, isSidechain: line.isSidechain, isMeta: queued.isMeta };
}

// A command of Claude Code's as the user typed it, or the text as it is.
function typed(text) {
  if (!/^\s*<command-\w+>/.test(text)) return text;
  const part = (name) => new RegExp(`<command-${name}>([\\s\\S]*?)</command-${name}>`).exec(text)?.[1].trim() ?? "";
  return `${part("name")} ${part("args")}`.trim();
}

// The files this page named below a prompt, which it uploaded (API-uploads-written-into-workspace),
// and the prompt without them.
const ATTACHED = /\n\nAttached files:\n((?:- \/[^\n]*\/\.brood\/uploads\/[^\n/]+(?:\n|$))+)$/;

function withFiles(text) {
  const named = ATTACHED.exec(text);
  if (!named) return { text, files: [] };
  return { text: text.slice(0, named.index), files: named[1].trimEnd().split("\n").map((file) => file.slice(2)) };
}

// What one line of a transcript, or of Claude Code's output, says: `{role, text}` of the user and
// the assistant, with the `images` and the `files` handed over, `{role: "tools", tools}` with the
// `id`, the `name`, what it is `about`, the files it `sent` to the user, and the
// `input` of each, `{role: "results", results}` with the `id` of the tool, its `text`, and whether
// it `failed`, `{role: "thought", text, seconds}`, and `{role: "report", about, text, failed}`.
// Each has the `uuid` both give the line. A thought took the time since `from`, when the line
// before came, in milliseconds. It is null for a line of a kind not known here.
function said(given, from) {
  const line = unqueued(given);
  const content = line.message?.content;
  if (!["user", "assistant"].includes(line.type) || !(typeof content === "string" || Array.isArray(content))) return null;
  // What a subagent said, and Claude Code's summary of what came before.
  if (line.isSidechain || line.isCompactSummary) return [];
  const { uuid, timestamp } = line;
  const blocks = typeof content === "string" ? [{ type: "text", text: content }] : content;
  const messages = [];
  // One that waited came before the lines around it.
  const isQueued = given !== line;
  const texts = [];
  for (const { text } of blocks.filter((b) => b?.type === "text" && typeof b.text === "string")) {
    const report = line.type === "user" ? reportOf(text, line.origin) : null;
    if (report) messages.push({ role: "report", ...report, uuid, at: timestamp, isQueued });
    else texts.push(text);
  }
  // What Claude Code told itself, such as the text of a skill: its transcript says `isMeta`, and
  // its output `isSynthetic`.
  if (line.isMeta || line.isSynthetic) return messages;
  const took = from ? Math.round((Date.parse(timestamp) - from) / 1000) : null;
  // Claude Code may keep the text of a thought to itself; that it thought still shows.
  const thoughts = blocks.filter((b) => b?.type === "thinking");
  const thought = thoughts.map((b) => b.thinking).filter((t) => typeof t === "string").join("\n\n").trim();
  const seconds = took >= 1 ? took : null;
  if (line.type === "assistant" && thoughts.length && (thought || seconds)) messages.push({ role: "thought", text: thought, seconds, uuid, at: timestamp });
  const text = (line.type === "user" ? texts.filter((t) => !ADDED.test(t)).map(typed) : texts).join("\n\n").trim();
  const images = line.type === "user" ? imagesOf(content) : [];
  if (text || images.length) messages.push({ role: line.type, ...(line.type === "user" ? withFiles(text) : { text }), images, uuid, at: timestamp });
  const tools = blocks.filter(isTool)
    .map((b) => ({ id: b.id, name: b.name, about: aboutOf(b.input), input: inputText(b.input), sent: sentBy(b.name, b.input) }));
  if (line.type === "assistant" && tools.length) messages.push({ role: "tools", tools, uuid, at: timestamp });
  const results = blocks.filter((b) => b?.type === "tool_result")
    .map((b) => ({ id: b.tool_use_id, text: resultText(b.content), images: imagesOf(b.content), failed: b.is_error === true }));
  if (line.type === "user" && results.length) messages.push({ role: "results", results, uuid, at: timestamp });
  return isQueued ? messages.map((message) => ({ ...message, isQueued })) : messages;
}

export const spoken = (line, from) => said(line, from) ?? [];

// The messages that the lines of a transcript hold, how many lines were of a kind known here, the
// `first` of these, how many messages `lead` it, and when the `last` came. `from` is when the line
// before them came. A prompt that waited is neither first nor last, since it has the time it was
// sent.
export function messagesOf(lines, from = null) {
  let first = null, last = from, lead = 0, known = 0;
  const messages = [];
  for (const line of parsed(lines)) {
    const read = said(line, last);
    if (!read) continue;
    known += 1;
    if (!line.isSidechain && line.type !== "attachment") {
      if (!first) [first, lead] = [line, messages.length];
      last = Date.parse(line.timestamp) || last;
    }
    messages.push(...read);
  }
  return { messages, known, first, lead: first ? lead : messages.length, last };
}

// What a part of a transcript calls its conversation: its title, else a prompt; null without one.
export function titleOf(lines) {
  let given = null, made = null, prompt = null;
  for (const line of parsed(lines)) {
    if (line.type === "custom-title" && line.customTitle) given = String(line.customTitle);
    if (line.type === "ai-title" && line.aiTitle) made = String(line.aiTitle);
    if (line.type === "last-prompt" && line.lastPrompt) prompt = String(line.lastPrompt);
  }
  const named = given ?? made ?? prompt ?? messagesOf(lines).messages.find((m) => m.role === "user")?.text;
  return named ? named.replace(/\s+/g, " ").trim().slice(0, 120) : null;
}

// The titles read in this page, by conversation and size, so that a menu opened again reads none.
const titles = new Map();

export async function title(workspace, { id, size }) {
  const key = `${workspace}\n${id}\n${size}`;
  if (!titles.has(key)) titles.set(key, titleOf((await answer(`${at(workspace)}/${id}`)).lines));
  return titles.get(key);
}

// How many messages the first look shows at least, where there are as many, and how many parts it
// reads for them: a part may hold the results of tools alone.
const FIRST_MESSAGES = 12;
const FIRST_PARTS = 5;

// The history of one conversation as far as it was read: its `messages`, and the positions in the
// transcript where what was read starts and ends.
export class History {
  constructor(workspace, id) {
    Object.assign(this, { workspace, id, messages: [], start: null, end: null, known: 0 });
    this.reading = Promise.resolve();
    // The first line known here, and when the last one came: a thought at the edge of a part took
    // the time since the line in the part beside it. Prompts that waited may `lead` the first line.
    this.first = null;
    this.lead = 0;
    this.lastAt = null;
    // The thoughts opened to be read, by their `uuid`.
    this.opened = new Set();
    // What the page drew of the tools, by their ids, so that one opened stays open.
    this.steps = new Map();
    // What stands there until the first read, and why the last read failed.
    this.inherited = [];
    this.error = null;
  }

  get shown() {
    return this.end === null ? this.inherited : this.messages;
  }

  // Whether what Claude Code's output named `uuid` was read here already.
  has(uuid) {
    return this.messages.some((m) => m.uuid === uuid);
  }

  get earlier() {
    return this.start > 0;
  }

  // Whether the transcript has lines and this page could read none of those it saw.
  get unreadable() {
    return this.end > 0 && this.known === 0;
  }

  // One read at a time, so that no part is added twice. An error leaves what was read.
  one(read) {
    const now = this.reading.then(read);
    this.reading = now.catch(() => {});
    return now;
  }

  part(query = "") {
    return answer(`${at(this.workspace)}/${this.id}${query}`);
  }

  // Reads the end of the transcript first, and what came since after that. It answers whether
  // there was anything new.
  latest() {
    return this.one(async () => {
      if (this.end === null) {
        const part = await this.part();
        this.end = part.end;
        this.start = part.end;
        this.before(part);
        for (let n = 1; n < FIRST_PARTS && this.earlier && this.messages.filter((m) => !["thought", "results", "report"].includes(m.role)).length < FIRST_MESSAGES; n += 1) {
          this.before(await this.part(`?before=${this.start}`));
        }
        return true;
      }
      let isNew = false;
      for (;;) {
        const part = await this.part(`?after=${this.end}`);
        // A transcript shorter than before was written anew, and is read from its end again.
        if (part.size < this.end) {
          const last = await this.part();
          Object.assign(this, { messages: [], start: last.end, end: last.end, known: 0, first: null, lead: 0, lastAt: null });
          this.before(last);
          return true;
        }
        if (part.end <= this.end) return isNew;
        this.end = part.end;
        const { messages, known, first, lead, last } = messagesOf(part.lines, this.lastAt);
        if (!this.first) Object.assign(this, { first, lead: this.messages.length + lead });
        this.lastAt = last;
        this.known += known;
        this.messages.push(...messages);
        isNew ||= messages.length > 0;
      }
    });
  }

  // Reads the part before what was read.
  more() {
    return this.one(async () => {
      if (this.earlier) this.before(await this.part(`?before=${this.start}`));
    });
  }

  before(part) {
    const { messages, known, first, lead, last } = messagesOf(part.lines);
    if (this.first && last) {
      const { uuid } = this.first;
      this.messages = this.messages.filter((m) => m.uuid !== uuid);
      this.messages.splice(this.lead, 0, ...spoken(this.first, last));
    }
    this.lead = first ? lead : this.lead + messages.length;
    this.first = first ?? this.first;
    this.lastAt ??= last;
    this.start = part.start;
    this.known += known;
    this.messages.unshift(...messages);
  }
}

// The messages with the tools used one after the other as one entry, each tool with its `result`
// once it is there. The files one handed to the user stand after it as an entry of their own.
export function grouped(messages) {
  const results = new Map(messages.flatMap((m) => (m.role === "results" ? m.results.map((r) => [r.id, r]) : [])));
  const shown = [];
  for (const message of messages) {
    if (message.role === "results") continue;
    if (message.role !== "tools") {
      shown.push(message);
      continue;
    }
    for (const tool of message.tools) {
      const result = results.get(tool.id) ?? null;
      if (shown.at(-1)?.role !== "tools") shown.push({ role: "tools", tools: [] });
      shown.at(-1).tools.push({ ...tool, result });
      if (tool.sent && result && !result.failed) shown.push({ role: "sent", id: tool.id, ...tool.sent });
    }
  }
  return shown;
}
