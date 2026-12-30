//! Cuts a process's two streams, standard output and standard error, into lines, each stream with
//! a buffer of its own: a line one stream begins is never ended by the other.

/// A line longer than this is cut into parts.
const MAX_LINE: usize = 16 * 1024;

/// The lines of a process's two streams, each without its end; a line longer than 16 KiB is cut
/// into parts.
#[derive(Default)]
pub struct Lines {
    out: Buffer,
    err: Buffer,
}

impl Lines {
    /// The lines `bytes` completes on standard error where `error`, else on standard output.
    pub fn push(&mut self, bytes: &[u8], error: bool) -> Vec<String> {
        self.buffer(error).push(bytes)
    }

    /// What is left of a line on each stream where it ended within one, standard output first,
    /// each with whether it is standard error.
    pub fn rest(&mut self) -> Vec<(String, bool)> {
        [false, true]
            .into_iter()
            .filter_map(|error| self.buffer(error).rest().map(|line| (line, error)))
            .collect()
    }

    /// Whether a line of standard error where `error`, else of standard output, is begun and not
    /// yet ended.
    pub fn open(&self, error: bool) -> bool {
        let buffer = if error { &self.err } else { &self.out };
        !buffer.0.is_empty()
    }

    fn buffer(&mut self, error: bool) -> &mut Buffer {
        if error { &mut self.err } else { &mut self.out }
    }
}

/// The part of one stream that no line end has ended yet.
#[derive(Default)]
struct Buffer(Vec<u8>);

impl Buffer {
    fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.0.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(end) = self.0.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.0.drain(..=end).collect();
            lines.push(text(&line[..line.len() - 1]));
        }
        while self.0.len() >= MAX_LINE {
            let part: Vec<u8> = self.0.drain(..MAX_LINE).collect();
            lines.push(text(&part));
        }
        lines
    }

    fn rest(&mut self) -> Option<String> {
        (!self.0.is_empty()).then(|| text(&std::mem::take(&mut self.0)))
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes.strip_suffix(b"\r").unwrap_or(bytes)).into_owned()
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-one-collector-shown-per-signal API-vscode-runs-with-guessed-uri
    use super::*;

    #[test]
    fn a_stream_is_cut_into_lines_without_their_ends() {
        let mut lines = Lines::default();
        assert_eq!(lines.push(b"one\r\ntw", false), ["one"]);
        assert_eq!(lines.push(b"o\nthree", false), ["two"]);
        assert_eq!(lines.rest(), [("three".to_string(), false)]);
        assert_eq!(lines.rest(), []);
        let long = vec![b'x'; MAX_LINE + 1];
        assert_eq!(lines.push(&long, false).len(), 1);
        assert_eq!(lines.rest(), [("x".to_string(), false)]);
    }

    #[test]
    fn a_line_split_across_chunks_of_both_streams_comes_whole_on_its_own_stream() {
        let mut lines = Lines::default();
        assert!(lines.push(b"Local: http://local", false).is_empty());
        assert!(lines.push(b"warn: slo", true).is_empty());
        assert_eq!(
            lines.push(b"host:5173/\nnext", false),
            ["Local: http://localhost:5173/"]
        );
        assert_eq!(lines.push(b"w start\n", true), ["warn: slow start"]);
        assert!(lines.push(b"half", true).is_empty());
        assert_eq!(
            lines.rest(),
            [("next".to_string(), false), ("half".to_string(), true)]
        );
    }
}
