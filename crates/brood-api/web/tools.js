// What Claude Code does with a tool, as text: while it runs, in a line of the history, and in full.
// Nothing here draws.

// The most of a tool's input, and of its result, that the page keeps.
const MOST = 10000;

function cut(text) {
  return text.length > MOST ? `${text.slice(0, MOST)}\n… ${text.length - MOST} characters more` : text;
}

// Whether a block of a message is the use of a tool.
export const isTool = (block) => block?.type === "tool_use" && typeof block.name === "string" && typeof block.id === "string";

const inLine = (text) => text.trim().replace(/\s+/g, " ").slice(0, 200);

// What a tool is used for, in a line: what Claude Code says of it, else what it works on.
export function aboutOf(input) {
  const { description, summary, file_path: file, command, pattern, query, url, skill, questions } = input ?? {};
  const about = [description, summary, file, command, pattern, query, url, skill, questions?.[0]?.question]
    .find((v) => typeof v === "string" && v.trim());
  return inLine(about ?? "");
}

// What the tools do while they run. One that is not here shows by its name.
const DOING = {
  Agent: "Running agent", Task: "Running agent", SendMessage: "Messaging agent", Read: "Reading", Edit: "Editing",
  Write: "Writing", NotebookEdit: "Editing", Grep: "Searching for", Glob: "Looking for", WebFetch: "Fetching",
  WebSearch: "Searching the web for", ToolSearch: "Looking for tools:", Skill: "Using skill",
};

export function doingWith(name, input) {
  const about = aboutOf(input);
  // The name of the file is enough while it runs.
  const short = about && about === input?.file_path ? about.split("/").pop() : about;
  // A command says itself what it does.
  if (name === "Bash") return short || "Running a command";
  return [DOING[name] ?? name, short].filter(Boolean).join(" ");
}

// A tool's input in full: each value by its name, one of several lines below it.
export function inputText(input) {
  if (!input || typeof input !== "object") return cut(String(input ?? ""));
  return cut(Object.entries(input).map(([name, value]) => {
    const text = typeof value === "string" ? value : JSON.stringify(value);
    return text.includes("\n") ? `${name}:\n${text}` : `${name}: ${text}`;
  }).join("\n"));
}

// The images of a message or a result that came with it, each as an address that loads nothing. An
// SVG is none of them, and one that lies elsewhere is not fetched.
export function imagesOf(content) {
  if (!Array.isArray(content)) return [];
  return content.map((b) => (b?.type === "image" ? b.source : null))
    .filter((s) => s?.type === "base64" && /^image\/(png|jpeg|gif|webp)$/.test(s.media_type) && /^[\w+/=\s]+$/.test(s.data))
    .map((s) => `data:${s.media_type};base64,${s.data}`);
}

// Whether the browser shows the file of this name as an image.
export const isImage = (path) => /\.(png|jpe?g|gif|webp)$/i.test(path);

// The files that a tool hands to the user, with what it says of them; null for any other tool.
export function sentBy(name, input) {
  const files = name === "SendUserFile" && Array.isArray(input?.files) ? input.files.filter((f) => typeof f === "string") : [];
  return files.length ? { files, caption: typeof input.caption === "string" ? input.caption : "" } : null;
}

export function resultText(content) {
  if (typeof content === "string") return cut(content);
  if (!Array.isArray(content)) return "";
  // An image that shows needs no word for it.
  return cut(content.filter((b) => !imagesOf([b]).length).map((b) => (typeof b?.text === "string" ? b.text : `[${b?.type ?? "unknown"}]`)).join("\n"));
}
