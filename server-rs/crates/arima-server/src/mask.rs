// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hides an agent's keys in its terminal output before HQ stores or sends it.
//!
//! shortcut: matches the key's exact bytes, so one that a program re-colours, wraps or encodes still shows; matching
//! the rendered screen would need a terminal emulator in HQ.

/// Shorter values (flags, ports, "production") are not secrets worth blanking out of every line.
const MIN_SECRET: usize = 8;

pub struct Masker {
    secrets: Vec<Vec<u8>>,
    /// A tail that may be the start of a key whose rest is in the next read.
    held: Vec<u8>,
}

impl Masker {
    #[must_use]
    pub fn new<'a>(values: impl IntoIterator<Item = &'a str>) -> Self {
        // Line by line: the terminal turns a multi-line key's newlines into CRLF.
        let secrets = values.into_iter().flat_map(str::lines).map(str::trim).filter(|l| l.len() >= MIN_SECRET).map(|l| l.as_bytes().to_vec()).collect();
        Self { secrets, held: Vec::new() }
    }

    #[must_use]
    pub fn holds_back(&self) -> bool {
        !self.held.is_empty()
    }

    /// The bytes that are safe to show now, keys replaced by `*` of the same length so the screen layout holds.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<u8> {
        let mut buf = std::mem::take(&mut self.held);
        buf.extend_from_slice(chunk);
        let matches: Vec<(usize, usize)> = self
            .secrets
            .iter()
            .flat_map(|s| buf.windows(s.len()).enumerate().filter(|(_, w)| *w == s.as_slice()).map(|(i, _)| (i, i + s.len())).collect::<Vec<_>>())
            .collect();
        let keep = self.secrets.iter().filter_map(|s| (1..s.len().min(buf.len() + 1)).rev().find(|n| buf.ends_with(&s[..*n]))).max().unwrap_or(0);
        let mut cut = buf.len() - keep;
        // Never split a whole match between what is shown now and what is held.
        while let Some(&(start, _)) = matches.iter().find(|&&(start, end)| start < cut && end > cut) {
            cut = start;
        }
        self.held = buf.split_off(cut);
        blank(&mut buf, &matches);
        buf
    }

    /// Releases the held tail once nothing more is coming for now.
    pub fn flush(&mut self) -> Vec<u8> {
        let mut buf = std::mem::take(&mut self.held);
        let matches: Vec<(usize, usize)> = self.secrets.iter().filter_map(|s| buf.windows(s.len()).position(|w| w == s.as_slice()).map(|i| (i, i + s.len()))).collect();
        blank(&mut buf, &matches);
        buf
    }
}

fn blank(buf: &mut [u8], matches: &[(usize, usize)]) {
    for &(start, end) in matches {
        let end = end.min(buf.len());
        if start < end {
            buf[start..end].fill(b'*');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Masker;

    const KEY: &str = "sk-test-0123456789";

    fn all(m: &mut Masker, chunks: &[&str]) -> String {
        let mut out: Vec<u8> = chunks.iter().flat_map(|c| m.push(c.as_bytes())).collect();
        out.extend(m.flush());
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_key_is_blanked_whole_or_split_across_any_reads() {
        let line = format!("KEY={KEY}\r\nagain {KEY} done");
        let want = line.replace(KEY, &"*".repeat(KEY.len()));
        for at in 0..=line.len() {
            assert_eq!(all(&mut Masker::new([KEY]), &[&line[..at], &line[at..]]), want, "split at {at}");
        }
        let bytes: Vec<String> = line.chars().map(String::from).collect();
        assert_eq!(all(&mut Masker::new([KEY]), &bytes.iter().map(String::as_str).collect::<Vec<_>>()), want);
    }

    #[test]
    fn ordinary_output_passes_and_only_a_possible_key_start_waits() {
        let mut m = Masker::new([KEY, "short", "line-one-secret\nline-two-secret"]);
        assert_eq!(m.push(b"ls short\r\n$ "), b"ls short\r\n$ ");
        assert!(!m.holds_back());
        assert_eq!(m.push(b"ask"), b"a", "\"sk\" may begin the key");
        assert!(m.holds_back());
        assert_eq!(m.flush(), b"sk");
        assert_eq!(all(&mut m, &["line-two-secret"]), "*".repeat(15));
    }
}
