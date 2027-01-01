// One Claude Code that stays open for a chat (API-chat-holds-one-restartable-claude). It runs as a
// Session
// of the Workspace; this page writes prompts and answers to its input and reads its output, both
// one JSON object per line. The same process serves claude.ai, where Remote Control is on in it, so
// what comes from there stands in the same output. Nothing here draws.
//
// The forms of the control requests are those the VS Code extension of Claude Code sends. Anthropic
// does not document them, so what is not known here is skipped, or refused where it wants an
// answer.

import { spoken } from "/conversations.js";
import { doingWith, isTool } from "/tools.js";

// How long Claude Code has for an answer to a control request. Remote Control has that long too
// (§7).
export const ANSWER_LIMIT = 30000;

// What makes the process one that a chat can hold.
const HELD = ["--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
  "--replay-user-messages", "--permission-prompt-tool", "stdio"];

// Whether a Session of the list is a Claude Code held open by a chat.
export function isHeld(session) {
  return session.kind === "process" && !session.exit
    && ["--input-format", "--permission-prompt-tool"].every((flag) => session.command.includes(flag));
}

function at(workspace) {
  return `/api/v1/workspaces/${encodeURIComponent(workspace)}`;
}

// Starts Claude Code in the Workspace with `args`, its input open, and answers its Session's id.
export async function start(workspace, args) {
  const response = await fetch(`${at(workspace)}/claude`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ open: true, args: [...HELD, ...args] }),
  });
  const answer = await response.json();
  if (!response.ok) throw new Error(answer.error ?? `refused with ${response.status}`);
  return answer.session;
}

// What a result says beside the answer: the models, the time, the turns, and the cost.
function metaOf(result, session) {
  const meta = [`Session ${session}`];
  const models = Object.keys(result.modelUsage ?? {});
  if (models.length) meta.push(models.join(", "));
  if (result.duration_ms != null) meta.push(`${(result.duration_ms / 1000).toFixed(1)} s`);
  if (result.num_turns != null) meta.push(`${result.num_turns} turns`);
  if (result.total_cost_usd != null) meta.push(`$${result.total_cost_usd.toFixed(4)}`);
  const denied = [...new Set((result.permission_denials ?? []).map((d) => d.tool_name).filter(Boolean))];
  if (denied.length) meta.push(`denied: ${denied.join(", ")}`);
  return meta.join(" · ");
}

// The process held open. `on` gets what happened: `change` for anything to draw, and with a value
// `named` (the id of a conversation that may have no transcript yet), `conversation` (the same once
// something was said), `result` (`{id, failed, text, meta}`), `suggestion`, `mode`, and `end` (why
// this page holds it no longer: `exit`, `taken`, or `closed`).
export class Held {
  constructor(workspace, session, on) {
    Object.assign(this, { workspace, session, on });
    // The conversation it writes, and the model of its last turn.
    this.conversation = null;
    this.named = null;
    this.model = null;
    // What was said since this page attached, as the transcript will hold it.
    this.live = [];
    // What each answer took, by the `uuid` of its last message.
    this.metas = new Map();
    // The prompts Claude Code has not finished, by their `uuid`, and each one it ever named.
    this.waiting = new Set();
    this.known = new Set();
    // The tools that run, by their ids: what each does as `text`, since when as `at`, and what the
    // subagent it runs does as `inner`.
    this.running = new Map();
    // Since when it works and since when it thinks, in milliseconds; null while it does not.
    this.since = null;
    this.thinking = null;
    // When its last line of this turn came, but for the echo of a prompt, which comes late.
    this.lastAt = null;
    // What Claude Code asks, by the id of its request: the request itself.
    this.questions = new Map();
    // `state` is `off`, `connecting`, `on`, or `failed`; `url` the remote session, `why` a reason.
    this.remote = { state: "off", url: null, why: null };
    // Its fast mode as it reported it last: `state` is `on`, `off`, or `cooldown`, null before it
    // said; `why` the code of what keeps it off, where something does.
    this.fast = { state: null, why: null };
    this.stderr = "";
    this.other = "";
    this.exit = null;
    this.error = null;
    this.over = null;
    this.inTurn = false;
    this.said = [];
    this.lastUuid = null;
    this.asked = new Map();
    // The requests whose answer came too late to count.
    this.late = new Set();
    this.count = 0;
    this.remoteCalls = 0;
    this.rest = "";
  }

  get busy() {
    return this.inTurn || this.waiting.size > 0;
  }

  // What it does now, as `text`, and since when, as `at`: it thinks, a tool runs, or neither is
  // known.
  get doing() {
    if (this.thinking != null) return { text: "Thinking", at: this.thinking };
    const last = [...this.running.values()].at(-1);
    if (!last) return { text: "Working", at: this.lastAt ?? this.since };
    return { text: [last.text, last.inner].filter(Boolean).join(" · "), at: last.at };
  }

  // Keeps since when it works, after anything that may have changed whether it does.
  clock() {
    this.since = this.busy ? this.since ?? Date.now() : null;
  }

  // Attaches to the Session, from its kept output on. It comes back once the Session is named, and
  // throws where it is not there.
  attach(wsBase) {
    return new Promise((resolve, reject) => {
      const socket = new WebSocket(`${wsBase}${at(this.workspace)}/process?session=${this.session}`);
      this.socket = socket;
      socket.addEventListener("message", (event) => {
        const message = JSON.parse(event.data);
        if (message.session !== undefined) return resolve();
        if (message.stdout !== undefined) return this.read(message.stdout);
        if (message.stderr !== undefined) {
          this.stderr = (this.stderr + message.stderr).slice(-20000);
        } else if (message.exit) {
          this.exit = message.exit;
          if (this.rest) this.line(this.rest);
          this.finish("exit");
        } else if (message.taken_over) {
          this.finish("taken");
        } else if (message.error) {
          this.error = message.error;
          this.finish("closed");
        }
      });
      socket.addEventListener("close", () => {
        this.finish("closed");
        // After the name above, this changes nothing.
        reject(new Error(this.error ?? "The connection to the Workspace closed."));
      });
    });
  }

  // This page holds the process no longer; it may run on.
  finish(why) {
    if (this.over) return;
    this.over = why;
    for (const { reject, timer } of this.asked.values()) {
      clearTimeout(timer);
      reject(new Error("Claude Code ended, or the connection to it closed."));
    }
    this.asked.clear();
    this.on("end", why);
  }

  // Leaves the process running.
  leave() {
    this.over ??= "left";
    this.socket?.close();
  }

  write(value) {
    if (this.over || this.socket?.readyState !== 1) throw new Error("The connection to Claude Code is closed.");
    this.socket.send(new TextEncoder().encode(`${JSON.stringify(value)}\n`));
  }

  // Sends a prompt, also while Claude Code works: it takes one after the other.
  prompt(text, uuid) {
    this.write({ type: "user", uuid, session_id: "", parent_tool_use_id: null, message: { role: "user", content: text } });
    this.waiting.add(uuid);
    this.clock();
    this.on("change");
  }

  // Sends a control request, and comes back with its answer.
  ask(request, label = "ask") {
    const id = `brood-${label}-${Date.now().toString(36)}-${this.count += 1}`;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.asked.delete(id);
        this.late.add(id);
        reject(Object.assign(new Error(`Claude Code did not answer within ${ANSWER_LIMIT / 1000} seconds.`), { late: true }));
      }, ANSWER_LIMIT);
      this.asked.set(id, { resolve, reject, timer });
      try {
        this.write({ type: "control_request", request_id: id, request });
      } catch (e) {
        clearTimeout(timer);
        this.asked.delete(id);
        reject(e);
      }
    });
  }

  // Asks Claude Code for what it offers, and comes back with its models in the form of
  // `modelsIn`; with none where it named none.
  async initialize() {
    const answer = await this.ask({ subtype: "initialize" });
    this.tookFast(answer);
    return Array.isArray(answer.models) ? modelsIn(answer.models) : [];
  }

  // The state of fast mode that `initialize`, `system/init`, and each result report.
  tookFast({ fast_mode_state: state, fast_mode_disabled_reason: why }) {
    if (typeof state === "string") this.fast = { state, why: typeof why === "string" ? why : null };
  }

  // Answers what Claude Code asked: `{behavior: "allow", updatedInput}` or
  // `{behavior: "deny", message}`.
  answer(id, response) {
    // Each is answered once, also where a click comes before the question is off the page.
    if (!this.questions.has(id)) return;
    this.write({ type: "control_response", response: { subtype: "success", request_id: id, response } });
    // The tool begins only now.
    const tool = this.running.get(this.questions.get(id).tool_use_id);
    if (tool) tool.at = Date.now();
    this.questions.delete(id);
    this.on("change");
  }

  // Whether a tool runs, and does not wait for the user's permission.
  runs(id) {
    return this.running.has(id) && ![...this.questions.values()].some((request) => request.tool_use_id === id);
  }

  // Switches Remote Control on or off in this process. It counts as on once Claude Code gave the
  // link of the remote session (§7). `remote` says how it went.
  async setRemote(enabled, name) {
    const call = this.remoteCalls += 1;
    const settle = (remote) => {
      if (call !== this.remoteCalls) return;
      this.remote = { url: null, why: null, ...remote };
      this.on("change");
    };
    const switched = (value) => this.ask({ subtype: "remote_control", enabled: value, ...(value && name ? { name } : {}) }, `remote-${value ? "on" : "off"}`);
    if (enabled) settle({ state: "connecting" });
    try {
      const answer = await switched(enabled);
      if (!enabled) return settle({ state: "off" });
      const url = linkOf(answer);
      if (!url) throw new Error("Claude Code gave no link of the remote session.");
      settle({ state: "on", url });
    } catch (e) {
      // One that connects after all would run unseen.
      if (enabled && e.late && !this.over) {
        switched(false).catch(() => settle({ state: "off", why: `${e.message} Whether it connected after that is not known.` }));
      }
      settle(enabled ? { state: "off", why: e.message } : { ...this.remote, why: e.message });
    }
  }

  read(text) {
    const lines = (this.rest + text).split("\n");
    this.rest = lines.pop();
    lines.forEach((line) => this.line(line));
  }

  line(text) {
    let line = null;
    try {
      line = JSON.parse(text);
    } catch { /* A line cut in the kept output, or no JSON. */ }
    if (line?.type) {
      this.hasLine = true;
      this.take(line);
      this.clock();
    }
    // Kept output may begin within a line.
    else if (text.trim() && (this.isStarting || this.hasLine)) this.other = `${this.other}${text}\n`.slice(-20000);
  }

  take(line) {
    // What a subagent says shows only as what Claude Code does.
    const isOwn = !line.parent_tool_use_id;
    const id = isOwn && typeof line.session_id === "string" ? line.session_id : "";
    if (id && id !== this.named) {
      this.named = id;
      this.on("named", id);
    }
    // Claude Code names a conversation before it has a transcript, which begins with what is said.
    // One without it cannot be resumed.
    if (id && id !== this.conversation && (line.type === "user" || line.type === "assistant")) {
      this.conversation = id;
      this.live = [];
      this.on("conversation", this.conversation);
    }
    switch (line.type) {
      case "system": return this.system(line);
      case "command_lifecycle": return this.lifecycle(line);
      case "user":
      case "assistant": return this.say(line, isOwn);
      case "result": return this.result(line);
      case "control_request": return this.question(line);
      case "control_cancel_request": return this.withdraw((id) => id === line.request_id);
      case "control_response": return this.answered(line.response ?? {});
      case "prompt_suggestion":
        if (typeof line.suggestion === "string") this.on("suggestion", line.suggestion.trim());
    }
  }

  system(line) {
    if (line.subtype === "init") {
      this.model = line.model ?? this.model;
      this.tookFast(line);
      this.inTurn = true;
    }
    // It comes again and again while Claude Code thinks; the thought itself comes once it is over.
    if (line.subtype === "thinking_tokens" && !line.parent_tool_use_id) this.thinking ??= this.lastAt ?? this.since ?? Date.now();
    if (typeof line.permissionMode === "string") this.on("mode", line.permissionMode);
    if (line.subtype === "bridge_state") {
      // Before the answer with the link, the answer itself says how it went.
      const { state, url } = this.remote;
      if (line.state === "failed" && state === "on") {
        this.remote = { state: "failed", url, why: line.detail ?? "the connection failed" };
      } else if (line.state === "connected" && state === "failed") {
        this.remote = { state: "on", url, why: null };
      } else if (line.state === "policy_disabled" && state !== "off") {
        this.remote = { state: "off", url: null, why: line.detail ?? "a policy of your organization switched it off" };
      }
    }
    this.on("change");
  }

  // Prompts of either side, as Claude Code takes them up.
  lifecycle({ command_uuid: uuid, state }) {
    if (!uuid) return;
    this.known.add(uuid);
    if (state === "queued" || state === "started") this.waiting.add(uuid);
    else this.waiting.delete(uuid);
    this.on("change");
  }

  say(line, isOwn) {
    const blocks = Array.isArray(line.message?.content) ? line.message.content : [];
    for (const { id, name, input } of blocks.filter(isTool)) {
      const text = doingWith(name, input);
      if (isOwn) this.running.set(id, { text, at: Date.parse(line.timestamp) || Date.now(), inner: "" });
      // An agent in the background has its result already, and shows no more.
      else if (this.running.has(line.parent_tool_use_id)) this.running.get(line.parent_tool_use_id).inner = text;
    }
    // A question whose tool has its result was answered, here or on the remote side.
    const done = new Set(blocks.filter((b) => b?.type === "tool_result").map((b) => b.tool_use_id));
    for (const id of done) this.running.delete(id);
    if (done.size) this.withdraw((id, request) => done.has(request.tool_use_id));
    if (isOwn && line.uuid) {
      if (line.isReplay) {
        this.known.add(line.uuid);
        this.waiting.delete(line.uuid);
      }
      const messages = spoken(line, this.thinking ?? this.lastAt ?? this.since);
      if (!line.isReplay) {
        this.lastAt = Date.parse(line.timestamp) || Date.now();
        this.thinking = null;
      }
      if (!this.live.some((m) => m.uuid === line.uuid)) this.live.push(...messages);
      if (line.type === "assistant") {
        const texts = messages.filter((m) => m.role === "assistant").map((m) => m.text);
        this.said.push(...texts);
        if (texts.length) this.lastUuid = line.uuid;
      }
      // What a command of Claude Code's says may come after the echo of its prompt, or before.
      this.inTurn = true;
    }
    this.on("change");
  }

  result(line) {
    // Claude Code that could not start says why. A conversation it has no transcript of, the chat
    // that started it begins anew instead of showing it.
    if (this.isStarting) this.startupFailure = line.startup_failure_reason;
    if (this.startupFailure === "resume_target_not_found") return;
    this.inTurn = false;
    this.since = null;
    this.tookFast(line);
    this.thinking = null;
    this.lastAt = null;
    this.running.clear();
    const given = typeof line.result === "string" ? line.result.trim() : "";
    // `subtype` names a failed run as `error_…`; `is_error` says it where Claude Code sets it.
    const failed = line.is_error === true || String(line.subtype ?? "").startsWith("error");
    const meta = metaOf(line, this.session);
    if (this.lastUuid) this.metas.set(this.lastUuid, meta);
    // A run stopped short, such as by its limit of turns, may give no result.
    const reasons = Array.isArray(line.errors) ? line.errors.filter((e) => typeof e === "string").join("\n") : "";
    const text = given && !this.said.includes(given) ? given
      : failed && !given ? reasons || `Claude Code stopped without a result (${line.subtype ?? "no subtype"}).` : null;
    this.said = [];
    this.lastUuid = null;
    this.on("result", { id: line.uuid, failed, text, meta });
    this.on("change");
  }

  question({ request_id: id, request }) {
    if (request?.subtype === "can_use_tool") {
      this.questions.set(id, request);
      this.on("change");
      return;
    }
    // Anything else, such as a form of an MCP server, would wait for an answer nobody can give
    // here.
    try {
      this.write({ type: "control_response", response: { subtype: "error", request_id: id, error: `The chat of Brood does not know ${request?.subtype}.` } });
    } catch { /* The process is gone. */ }
  }

  withdraw(isGone) {
    for (const [id, request] of this.questions) if (isGone(id, request)) this.questions.delete(id);
    this.on("change");
  }

  answered({ request_id: id, subtype, response, error }) {
    if (this.late.has(id)) return;
    const asked = this.asked.get(id);
    if (asked) {
      this.asked.delete(id);
      clearTimeout(asked.timer);
      if (subtype === "success") asked.resolve(response ?? {});
      else asked.reject(new Error(error ?? "Claude Code refused it."));
      return;
    }
    // Claude Code repeats an answer it got, so a question in the kept output shows as answered.
    if (this.questions.delete(id)) this.on("change");
    // What an earlier page switched stands in the kept output.
    const [, kind] = /^brood-remote-(on|off)-/.exec(id ?? "") ?? [];
    if (!kind || subtype !== "success" || this.remote.state === "connecting") return;
    this.remote = kind === "on" && linkOf(response) ? { state: "on", url: linkOf(response), why: null } : { state: "off", url: null, why: null };
    this.on("change");
  }
}

// The link of a remote session, where Claude Code gave one that a page may open.
function linkOf(answer) {
  const url = answer?.session_url;
  return typeof url === "string" && url.startsWith("https://") ? url : null;
}

// The models of Claude Code's answer to `initialize`, in the form the menus read and a page keeps:
// each with its `value`, its `displayName`, the model `resolvedModel` it stands for, whether it
// belongs under *More models* (`overflow`), its effort levels `efforts`, null where it takes
// each, and `fast` where it takes fast mode. The entry of `value` "default" is Claude Code's
// default.
function modelsIn(models) {
  return models.filter((m) => typeof m?.value === "string" && typeof m.displayName === "string")
    .map(({ value, displayName, resolvedModel, overflow, supportsEffort, supportedEffortLevels, supportsFastMode }) => ({
      value,
      displayName,
      resolvedModel: resolvedModel ?? value,
      overflow: overflow === true,
      efforts: supportsEffort ? supportedEffortLevels ?? null : [],
      ...(supportsFastMode === true ? { fast: true } : {}),
    }));
}

// The models of a fixed list of `[value, displayName]`, in the form of `modelsIn` without
// `overflow` and `efforts`: each listed, and taking each effort.
export function fixedModels(list) {
  return list.map(([value, displayName]) => ({ value, displayName, resolvedModel: value }));
}

// The entry of `model` among `models` in the form of `modelsIn`, by its value, or else by the
// model it stands for; the default by "".
export function modelOf(models, model) {
  const value = model || "default";
  return models.find((m) => m.value === value)
    ?? models.find((m) => m.value !== "default" && m.resolvedModel === value);
}

// The effort levels `model` takes: null where it takes each, or where it is not among `models`.
export function effortsOf(models, model) {
  return modelOf(models, model)?.efforts ?? null;
}

// Whether `model` takes fast mode, as Claude Code named it among `models`.
export function takesFast(models, model) {
  return modelOf(models, model)?.fast === true;
}

// The model the default stands for.
export function defaultModel(models) {
  return modelOf(models, "")?.resolvedModel;
}

// The models a menu lists by themselves, as `[value, displayName]`: neither the default nor those
// under *More models*.
export function listedModels(models) {
  return models.filter((m) => !m.overflow && m.value !== "default").map((m) => [m.value, m.displayName]);
}

// The models under *More models*, as `[value, displayName]`.
export function moreModels(models) {
  return models.filter((m) => m.overflow).map((m) => [m.value, m.displayName]);
}
