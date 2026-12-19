//! `/api/v1/workspaces/{name}/conversations`: the conversations with Claude Code of a Workspace's
//! folder, and their transcripts, passed on as they are (API-conversations-read-from-transcripts).
//! Claude Code's format is internal, so no line is parsed, kept, or logged here (§5).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_client::{ClientError, Connection, EntryKind, SessionInfo};
use brood_core::Backend;
use serde::Deserialize;
use serde_json::json;

use crate::{Shared, claude_argv, client_error, connection, error};

/// The most bytes of a transcript one answer holds, but for one line that is longer (§3).
const PART: u64 = 1 << 20;

/// The longest line read; a longer one is refused, so that the memory it costs has a limit.
const MAX_LINE: u64 = 16 << 20;

/// How long the Workspace may take to name its folder, or Claude Code what runs.
const ASK_LIMIT: Duration = Duration::from_secs(15);

/// The longest name of a project's folder that Claude Code does not shorten.
const MAX_NAME: usize = 200;

/// Says Claude Code's configuration folder, `$1` where it is given, and the working folder without
/// links, as Claude Code sees it. The login shell runs it, which may print before.
const FOLDERS: &str = r#"
printf '%s\n' "brood-says=${1:-${CLAUDE_CONFIG_DIR:-$HOME/.claude}}" "brood-says=$(pwd -P)"
"#;

/// Says for each pid given the Session of the Brood Server it runs in, where it runs in one.
const SESSIONS: &str = r#"
for pid; do
  tr '\0' '\n' 2>/dev/null <"/proc/$pid/environ" \
    | sed -n "s/^BROOD_SESSION=\([0-9][0-9]*\)$/brood-says=$pid \1/p"
done
"#;

/// Prints up to `$4` bytes of the file `$1`, those `after` or `before` the position `$3`, or the
/// last ones without it, as `$2` says. One byte more stands in front, which tells whether a line
/// begins there, but at the start of the file. A first line says the size of the file, where the
/// bytes start and end, and whether that byte is there.
const READ: &str = r#"
[ -f "$1" ] && [ -r "$1" ] || exit 44
size=$(wc -c <"$1") || exit 45
size=$((size))
at=${3:-$size}
[ "$at" -gt "$size" ] && at=$size
if [ "$2" = after ]; then
  from=$at; to=$((at + $4)); [ "$to" -gt "$size" ] && to=$size
else
  from=$((at - $4)); to=$at; [ "$from" -lt 0 ] && from=0
fi
more=0
[ "$from" -gt 0 ] && from=$((from - 1)) && more=1
echo "$size $from $to $more"
tail -c "+$((from + 1))" "$1" | head -c "$((to - from))"
"#;

/// The name Claude Code gives the folder of a project's transcripts: the working folder with each
/// character that is no letter or digit replaced, as JavaScript counts them.
fn project(folder: &str) -> String {
    let replaced = |c: char| match c {
        c if c.is_ascii_alphanumeric() => c.to_string(),
        c => "-".repeat(c.len_utf16()),
    };
    folder.chars().map(replaced).collect()
}

/// Whether `id` is a UUID, as each conversation's id is (§4).
fn is_uuid(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12])
        && parts
            .iter()
            .all(|p| p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// What the lines `brood-says=` of `output` say.
fn said(output: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(output)
        .lines()
        .filter_map(|l| l.strip_prefix("brood-says="))
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect()
}

fn script(script: &str, args: &[&str]) -> Vec<String> {
    ["sh", "-c", script, "brood"]
        .iter()
        .chain(args)
        .map(|a| a.to_string())
        .collect()
}

/// The folder of the transcripts of `folder`, or why there is none.
async fn transcripts<B: Backend>(
    shared: &Shared<B>,
    connection: &mut Connection,
    folder: &str,
) -> Result<String, Box<Response>> {
    let bad = |e: &str| Box::new(error(StatusCode::BAD_GATEWAY, e.to_string()));
    let given = shared.claude_folder.as_deref().unwrap_or_default();
    let argv = script(FOLDERS, &[given]);
    let asked = tokio::time::timeout(ASK_LIMIT, connection.capture(&argv, folder, true)).await;
    let (_, output, _) = match asked {
        Ok(Ok(answer)) => answer,
        Ok(Err(e)) => return Err(Box::new(client_error(e))),
        Err(_) => return Err(bad("the Workspace's login shell did not answer in time")),
    };
    let said = said(&output);
    let [config, folder] = said.as_slice() else {
        return Err(bad(
            "the Workspace did not name Claude Code's configuration folder",
        ));
    };
    let name = project(folder);
    if name.len() > MAX_NAME {
        return Err(Box::new(error(
            StatusCode::NOT_IMPLEMENTED,
            format!("Claude Code shortens the name of {folder}, so Brood finds no conversation"),
        )));
    }
    Ok(format!("{}/projects/{name}", config.trim_end_matches('/')))
}

/// The live conversations in the container by their id, each with the Session of Brood that runs
/// it, as `claude agents --json` names them; or why it does not (§2). It names no process of
/// another container, though both share one configuration folder.
async fn live<B: Backend>(
    shared: &Shared<B>,
    connection: &mut Connection,
    folder: &str,
) -> Result<HashMap<String, Option<u64>>, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Agent {
        session_id: Option<String>,
        pid: Option<u64>,
    }
    let argv = claude_argv(&shared.claude, &["agents".into(), "--json".into()]);
    let asked = tokio::time::timeout(ASK_LIMIT, connection.capture(&argv, folder, true)).await;
    let (code, output, _) = asked
        .map_err(|_| "`claude agents --json` did not answer in time".to_string())?
        .map_err(|e| e.to_string())?;
    if code != 0 {
        return Err(format!("`claude agents --json` ended with status {code}"));
    }
    // The login shell may print before.
    let text = String::from_utf8_lossy(&output);
    let starts = text
        .char_indices()
        .filter(|(at, c)| *c == '[' && (*at == 0 || text.as_bytes()[at - 1] == b'\n'));
    let agents: Vec<Agent> = starts
        .filter_map(|(at, _)| serde_json::from_str(text[at..].trim()).ok())
        .next()
        .ok_or("`claude agents --json` printed no list")?;
    let pids: Vec<String> = agents
        .iter()
        .filter_map(|a| a.pid.map(|p| p.to_string()))
        .collect();
    let mut sessions: HashMap<u64, u64> = HashMap::new();
    if !pids.is_empty() {
        let pids: Vec<&str> = pids.iter().map(String::as_str).collect();
        let argv = script(SESSIONS, &pids);
        // Without an answer, no Session is named.
        if let Ok(Ok((_, output, _))) =
            tokio::time::timeout(ASK_LIMIT, connection.capture(&argv, "", false)).await
        {
            sessions = said(&output)
                .iter()
                .filter_map(|l| l.split_once(' '))
                .filter_map(|(pid, id)| Some((pid.parse().ok()?, id.parse().ok()?)))
                .collect();
        }
    }
    Ok(agents
        .into_iter()
        .filter_map(|a| Some((a.session_id?, a.pid.and_then(|p| sessions.get(&p).copied()))))
        .collect())
}

/// Whether the command of a Session goes on with the conversation `id` itself, not with a copy.
fn goes_on_with(command: &[String], id: &str) -> bool {
    command.windows(2).any(|w| w[0] == "--resume" && w[1] == id)
        && !command.iter().any(|a| a == "--fork-session")
}

/// `GET /api/v1/workspaces/{name}/conversations`: the conversations of the Workspace's folder, the
/// latest first, each with its state (§1, §2).
pub(crate) async fn list<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
) -> Response {
    let (mut opened, folder) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let (mut asking, mut listing) = (opened.clone_handle(), opened.clone_handle());
    let files = async {
        let at = transcripts(&shared, &mut opened, &folder).await?;
        match opened.list_dir(&at).await {
            Ok(entries) => Ok(entries),
            // Claude Code never ran there.
            Err(e) if e.is_not_found() => Ok(Vec::new()),
            Err(e) => Err(Box::new(client_error(e))),
        }
    };
    let (files, live, sessions) = tokio::join!(
        files,
        live(&shared, &mut asking, &folder),
        tokio::time::timeout(ASK_LIMIT, listing.sessions())
    );
    // Without the Sessions, one that goes on with a conversation unnamed stays unseen.
    let (running, live) = match sessions {
        Ok(Ok(all)) => (all.into_iter().filter(|s| s.exit.is_none()).collect(), live),
        Ok(Err(e)) => (Vec::new(), Err(format!("the Sessions are not known: {e}"))),
        Err(_) => (
            Vec::new(),
            Err("the Sessions were not listed in time".into()),
        ),
    };
    let running: Vec<SessionInfo> = running;
    let files = match files {
        Ok(files) => files,
        Err(refused) => return *refused,
    };
    let mut found: Vec<_> = files
        .into_iter()
        .filter(|e| e.kind == EntryKind::File)
        .filter_map(|e| {
            let id = e.name.strip_suffix(".jsonl").filter(|id| is_uuid(id))?;
            Some((id.to_string(), e.modified, e.size))
        })
        .collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let conversations: Vec<_> = found
        .into_iter()
        .map(|(id, changed, size)| {
            let named = live.as_ref().ok().and_then(|live| live.get(&id));
            // Until Claude Code names itself, as while it asks for a login, its command tells.
            let told = live.as_ref().ok();
            let resumed = running
                .iter()
                .filter(|s| !told.is_some_and(|live| live.values().any(|v| *v == Some(s.id))))
                .find(|s| goes_on_with(&s.command, &id));
            let (state, session) = match (named, resumed, &live) {
                (Some(session), ..) => {
                    let held = session.filter(|id| running.iter().any(|s| s.id == *id));
                    ("running", held)
                }
                (None, Some(session), _) => ("running", Some(session.id)),
                (None, None, Ok(_)) => ("ended", None),
                (None, None, Err(_)) => ("unknown", None),
            };
            json!({ "id": id, "changed": changed, "size": size, "state": state, "session": session })
        })
        .collect();
    Json(json!({ "conversations": conversations, "unknown": live.err() })).into_response()
}

/// Which part of a transcript is asked for: the bytes before or after a position, or the last.
#[derive(Deserialize)]
pub(crate) struct At {
    before: Option<u64>,
    after: Option<u64>,
}

/// Whole lines of a transcript: the positions they start and end at, and the size of the file.
struct Part {
    start: u64,
    end: u64,
    size: u64,
    lines: Vec<u8>,
}

/// The whole lines among `bytes`, which start at `from` in the file: at most `PART` of them, or the
/// one line nearest to the position asked for. `None` where they hold no whole line.
fn whole(bytes: &[u8], from: u64, more: bool, after: bool) -> Option<(u64, u64, &[u8])> {
    let newline = |b: &u8| *b == b'\n';
    // Behind the first newline a line begins; at the start of the file one does anyway.
    let first = match more {
        true => bytes.iter().position(newline)? + 1,
        false => 0,
    };
    let last = bytes.iter().rposition(newline)? + 1;
    if last <= first {
        return None;
    }
    let (mut first, mut last) = (first, last);
    if (last - first) as u64 > PART {
        // Only a search for one long line reads more than a part.
        if after {
            last = first + bytes[first..].iter().position(newline)? + 1;
        } else {
            first = bytes[first..last - 1]
                .iter()
                .rposition(newline)
                .map_or(first, |at| first + at + 1);
        }
    }
    Some((from + first as u64, from + last as u64, &bytes[first..last]))
}

/// The part of the transcript `file` that `at` asks for, or `None` where there is no such file.
async fn part(
    connection: &mut Connection,
    file: &str,
    at: &At,
) -> Result<Option<Part>, Box<Response>> {
    let bad = |e: String| Box::new(error(StatusCode::BAD_GATEWAY, e));
    let (which, position) = match at.after {
        Some(after) => ("after", Some(after)),
        None => ("before", at.before),
    };
    let position = position.map_or(String::new(), |p| p.to_string());
    let mut most = PART;
    loop {
        let argv = script(READ, &[file, which, &position, &most.to_string()]);
        let asked = tokio::time::timeout(ASK_LIMIT, connection.capture(&argv, "", false)).await;
        let (code, output, stderr) = asked
            .map_err(|_| bad("the transcript was not read in time".into()))?
            .map_err(|e: ClientError| Box::new(client_error(e)))?;
        match code {
            0 => {}
            44 => return Ok(None),
            _ => return Err(bad(format!("the transcript cannot be read: {stderr}"))),
        }
        let unread = || bad("the Workspace did not answer with a part of the transcript".into());
        let head = output.iter().position(|b| *b == b'\n').ok_or_else(unread)?;
        let numbers: Vec<u64> = String::from_utf8_lossy(&output[..head])
            .split(' ')
            .filter_map(|n| n.parse().ok())
            .collect();
        let [size, from, to, more] = numbers[..] else {
            return Err(unread());
        };
        let bytes = &output[head + 1..];
        if let Some((start, end, lines)) = whole(bytes, from, more == 1, which == "after") {
            return Ok(Some(Part {
                start,
                end,
                size,
                lines: lines.to_vec(),
            }));
        }
        // No whole line: there is none on this side, or it is longer than what was read.
        let exhausted = match which {
            "after" => to >= size,
            // With a byte in front, the first line was cut at its first byte.
            _ => from == 0 && more == 0,
        };
        if exhausted {
            // What follows goes on at the position asked for; before it there is nothing more.
            let here = at.after.map_or(0, |after| after.min(size));
            return Ok(Some(Part {
                start: here,
                end: here,
                size,
                lines: Vec::new(),
            }));
        }
        if most >= MAX_LINE {
            return Err(bad(format!(
                "a line of the transcript is longer than {MAX_LINE} bytes"
            )));
        }
        most *= 4;
    }
}

/// `GET /api/v1/workspaces/{name}/conversations/{id}?before=&after=`: whole lines of a transcript,
/// the last ones where no position is given (§3).
pub(crate) async fn read<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path((name, id)): Path<(String, String)>,
    Query(at): Query<At>,
) -> Response {
    if !is_uuid(&id) {
        return error(StatusCode::BAD_REQUEST, "a conversation's id is a UUID");
    }
    if at.before.is_some() && at.after.is_some() {
        return error(
            StatusCode::BAD_REQUEST,
            "the query names both `before` and `after`",
        );
    }
    // The shell in the container counts up to this.
    if at.before.max(at.after) > Some(i64::MAX as u64) {
        return error(StatusCode::BAD_REQUEST, "the position is too large");
    }
    let (mut opened, folder) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let file = match transcripts(&shared, &mut opened, &folder).await {
        Ok(at) => format!("{at}/{id}.jsonl"),
        Err(refused) => return *refused,
    };
    match part(&mut opened, &file, &at).await {
        Ok(Some(part)) => Json(json!({
            "start": part.start,
            "end": part.end,
            "size": part.size,
            "lines": String::from_utf8_lossy(&part.lines),
        }))
        .into_response(),
        Ok(None) => error(
            StatusCode::NOT_FOUND,
            format!("no conversation {id} in the folder of {name}"),
        ),
        Err(refused) => *refused,
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: API-conversations-read-from-transcripts
    use super::*;

    #[test]
    fn a_folder_is_named_as_claude_code_names_it() {
        assert_eq!(project("/workspaces/brood"), "-workspaces-brood");
        assert_eq!(project("/a b.ü/x_1"), "-a-b---x-1");
        assert_eq!(project("/\u{1F600}"), "---");
    }

    #[test]
    fn only_a_uuid_is_an_id() {
        assert!(is_uuid("fe486e47-777c-415a-90d7-cdee752940a4"));
        for id in [
            "",
            "../x",
            "fe486e47-777c-415a-90d7-cdee752940a",
            "fe486e47-777c-415a-90d7-cdee75294/a4",
        ] {
            assert!(!is_uuid(id), "{id}");
        }
    }

    #[test]
    fn a_part_holds_whole_lines_alone() {
        // At the start of the file, with a last line that is still being written.
        assert_eq!(
            whole(b"one\ntwo\nth", 0, false, true),
            Some((0, 8, &b"one\ntwo\n"[..]))
        );
        // Further on, where the byte in front ends a line, and where it is inside one.
        assert_eq!(
            whole(b"\ntwo\n", 3, true, true),
            Some((4, 8, &b"two\n"[..]))
        );
        assert_eq!(
            whole(b"ne\ntwo\n", 1, true, false),
            Some((4, 8, &b"two\n"[..]))
        );
        assert_eq!(whole(b"e\nthr", 7, true, true), None);
        // Behind a blank first line, the byte in front is the first of the file.
        assert_eq!(whole(b"\nth", 0, true, true), None);
        assert_eq!(whole(b"", 5, true, true), None);
    }
}
