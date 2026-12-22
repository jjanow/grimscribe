//! A small reader for Valve's text KeyValues files (`libraryfolders.vdf`, `appmanifest_*.acf`).
//!
//! It never fails: a damaged or cut-off file gives whatever could be read before and around the
//! damage, because one bad line in a Steam file should not hide the libraries listed above it.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Block(Vec<Entry>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub value: Value,
}

enum Token {
    Text(String),
    Open,
    Close,
}

/// Steam's files nest three or four blocks deep. Reading stops at this depth, so a damaged file can't
/// build something too deep to walk or free.
const MAX_DEPTH: usize = 64;

/// Parses a whole file into its top-level entries.
pub fn parse(text: &str) -> Vec<Entry> {
    let bytes = text.trim_start_matches('\u{feff}').as_bytes();
    let mut at = 0;
    // The blocks being read, outermost first, each with its key. The first one is the file itself.
    let mut open: Vec<(String, Vec<Entry>)> = vec![(String::new(), Vec::new())];
    let mut key: Option<String> = None;
    while let Some(token) = next_token(bytes, &mut at) {
        match token {
            Token::Text(text) => match key.take() {
                None => key = Some(text),
                Some(key) => push(&mut open, key, Value::Text(text)),
            },
            Token::Open if open.len() > MAX_DEPTH => break,
            Token::Open => open.push((key.take().unwrap_or_default(), Vec::new())),
            Token::Close => {
                key = None;
                close_block(&mut open);
            }
        }
    }
    while open.len() > 1 {
        close_block(&mut open);
    }
    open.pop().map(|(_, entries)| entries).unwrap_or_default()
}

fn push(open: &mut [(String, Vec<Entry>)], key: String, value: Value) {
    if let Some((_, entries)) = open.last_mut() {
        entries.push(Entry { key, value });
    }
}

/// Moves the innermost block into the one around it. A `}` too many is ignored.
fn close_block(open: &mut Vec<(String, Vec<Entry>)>) {
    if open.len() > 1
        && let Some((key, entries)) = open.pop()
    {
        push(open, key, Value::Block(entries));
    }
}

/// The next token, or `None` at the end of the file or inside a string that never ends.
fn next_token(s: &[u8], at: &mut usize) -> Option<Token> {
    let skip_until = |at: &mut usize, stop: &dyn Fn(u8) -> bool| {
        while s.get(*at).is_some_and(|&c| !stop(c)) {
            *at += 1;
        }
    };
    loop {
        skip_until(at, &|c| !c.is_ascii_whitespace());
        let start = *at;
        match *s.get(start)? {
            b'/' if s.get(start + 1) == Some(&b'/') => skip_until(at, &|c| c == b'\n'),
            // A platform condition such as `[$WIN32]`.
            b'[' => {
                skip_until(at, &|c| c == b']' || c == b'\n');
                *at += 1;
            }
            b'{' => {
                *at += 1;
                return Some(Token::Open);
            }
            b'}' => {
                *at += 1;
                return Some(Token::Close);
            }
            b'"' => {
                *at += 1;
                return quoted(s, at).map(Token::Text);
            }
            _ => {
                skip_until(at, &|c| {
                    c.is_ascii_whitespace() || matches!(c, b'{' | b'}' | b'"')
                });
                return Some(Token::Text(
                    String::from_utf8_lossy(&s[start..*at]).into_owned(),
                ));
            }
        }
    }
}

/// The rest of a quoted string whose opening quote was just read.
fn quoted(s: &[u8], at: &mut usize) -> Option<String> {
    let mut out = Vec::new();
    loop {
        let c = *s.get(*at)?;
        *at += 1;
        match c {
            b'"' => return Some(String::from_utf8_lossy(&out).into_owned()),
            b'\\' => {
                let escaped = *s.get(*at)?;
                *at += 1;
                match escaped {
                    b'\\' | b'"' => out.push(escaped),
                    b'n' => out.push(b'\n'),
                    b't' => out.push(b'\t'),
                    // Not an escape: a path somebody wrote with single backslashes.
                    other => out.extend([b'\\', other]),
                }
            }
            other => out.push(other),
        }
    }
}

/// The value of `key` in any letter case, the last one if it is repeated.
pub fn get<'a>(entries: &'a [Entry], key: &str) -> Option<&'a Value> {
    entries
        .iter()
        .rev()
        .find(|e| e.key.eq_ignore_ascii_case(key))
        .map(|e| &e.value)
}

/// The text of `key`, if it is there and not a block.
pub fn text<'a>(entries: &'a [Entry], key: &str) -> Option<&'a str> {
    match get(entries, key)? {
        Value::Text(text) => Some(text),
        Value::Block(_) => None,
    }
}

/// The entries of the block `key`; none if it is missing or not a block.
pub fn block<'a>(entries: &'a [Entry], key: &str) -> &'a [Entry] {
    match get(entries, key) {
        Some(Value::Block(entries)) => entries,
        _ => &[],
    }
}
