// The conversations with Claude Code of a Workspace's folder, and what their transcripts say
// (API-chat-holds-one-claude-open). Claude Code's format is internal and changes between its
// versions, so a line this page does not know is skipped (§15). Nothing of it is stored (§14).

import { aboutOf, inputText, isTool, resultText } from "/tools.js";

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

// What Claude Code or an editor puts into a user's message beside what the user wrote.
const ADDED = /^\s*<(task-notification|system-reminder|local-command-\w+|bash-\w+|ide_\w+)\b/;

// A command of Claude Code's as the user typed it, or the text as it is.
function typed(text) {
  if (!/^\s*<command-\w+>/.test(text)) return text;
  const part = (name) => new RegExp(`<command-${name}>([\\s\\S]*?)</command-${name}>`).exec(text)?.[1].trim() ?? "";
  return `${part("name")} ${part("args")}`.trim();
}

// What one line of a transcript, or of Claude Code's output, says: `{role, text}` of the user and the
// assistant, `{role: "tools", tools}` with the `id`, the `name`, what it is `about`, and the `input` of
// each, `{role: "results", results}` with the `id` of the tool, its `text`, and whether it `failed`, and
// `{role: "thought", text, seconds}`. Each has the `uuid` both give the line. A thought took the time
// since `from`, when the line before came, in milliseconds. It is null for a line of a kind not known
// here.
function said(line, from) {
  const content = line.message?.content;
  if (!["user", "assistant"].includes(line.type) || !(typeof content === "string" || Array.isArray(content))) return null;
  // What a subagent said, what Claude Code told itself, and its summary of what came before.
  if (line.isSidechain || line.isMeta || line.isCompactSummary) return [];
  const { uuid, timestamp } = line;
  const messages = [];
  const took = from ? Math.round((Date.parse(timestamp) - from) / 1000) : null;
  const blocks = typeof content === "string" ? [{ type: "text", text: content }] : content;
  // Claude Code may keep the text of a thought to itself; that it thought still shows.
  const thoughts = blocks.filter((b) => b?.type === "thinking");
  const thought = thoughts.map((b) => b.thinking).filter((t) => typeof t === "string").join("\n\n").trim();
  const seconds = took >= 1 ? took : null;
  if (line.type === "assistant" && thoughts.length && (thought || seconds)) messages.push({ role: "thought", text: thought, seconds, uuid, at: timestamp });
  const texts = blocks.filter((b) => b?.type === "text" && typeof b.text === "string").map((b) => b.text);
  const text = (line.type === "user" ? texts.filter((t) => !ADDED.test(t)).map(typed) : texts).join("\n\n").trim();
  if (text) messages.push({ role: line.type, text, uuid, at: timestamp });
  const tools = blocks.filter(isTool)
    .map((b) => ({ id: b.id, name: b.name, about: aboutOf(b.input), input: inputText(b.input) }));
  if (line.type === "assistant" && tools.length) messages.push({ role: "tools", tools, uuid, at: timestamp });
  const results = blocks.filter((b) => b?.type === "tool_result")
    .map((b) => ({ id: b.tool_use_id, text: resultText(b.content), failed: b.is_error === true }));
  if (line.type === "user" && results.length) messages.push({ role: "results", results, uuid, at: timestamp });
  return messages;
}

export const spoken = (line, from) => said(line, from) ?? [];

// The messages that the lines of a transcript hold, how many lines were of a kind known here, the
// `first` of these, and when the `last` came. `from` is when the line before them came.
export function messagesOf(lines, from = null) {
  let first = null, last = from;
  const read = parsed(lines).map((line) => {
    const messages = said(line, last);
    if (messages && !line.isSidechain) {
      first ??= line;
      last = Date.parse(line.timestamp) || last;
    }
    return messages;
  }).filter(Boolean);
  return { messages: read.flat(), known: read.length, first, last };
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
    // The first line known here, and when the last one came: a thought at the edge of a part took the
    // time since the line in the part beside it.
    this.first = null;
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
        for (let n = 1; n < FIRST_PARTS && this.earlier && this.messages.filter((m) => !["thought", "results"].includes(m.role)).length < FIRST_MESSAGES; n += 1) {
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
          Object.assign(this, { messages: [], start: last.end, end: last.end, known: 0, first: null, lastAt: null });
          this.before(last);
          return true;
        }
        if (part.end <= this.end) return isNew;
        this.end = part.end;
        const { messages, known, first, last } = messagesOf(part.lines, this.lastAt);
        this.first ??= first;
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
    const { messages, known, first, last } = messagesOf(part.lines);
    if (this.first && last) {
      const { uuid } = this.first;
      this.messages = [...spoken(this.first, last), ...this.messages.filter((m) => m.uuid !== uuid)];
    }
    this.first = first ?? this.first;
    this.lastAt ??= last;
    this.start = part.start;
    this.known += known;
    this.messages.unshift(...messages);
  }
}

// The messages with the tools used one after the other as one entry, each tool with its `result` once
// it is there.
export function grouped(messages) {
  const results = new Map(messages.flatMap((m) => (m.role === "results" ? m.results.map((r) => [r.id, r]) : [])));
  const shown = [];
  for (const message of messages) {
    if (message.role === "results") continue;
    if (message.role !== "tools") {
      shown.push(message);
      continue;
    }
    if (shown.at(-1)?.role !== "tools") shown.push({ role: "tools", tools: [] });
    shown.at(-1).tools.push(...message.tools.map((tool) => ({ ...tool, result: results.get(tool.id) ?? null })));
  }
  return shown;
}
