//! Checks a `REGEXP_LIKE` pattern against the RE2 syntax and the forms E0F-12.4 refuses.
//!
//! The checker reads the pattern as RE2's parser does with its default flags, and fails where
//! that parser fails, so that a model never holds a pattern an engine rejects at run time
//! (E0F-12.3). It never compiles nor runs the pattern: it only decides whether the text is
//! accepted.

mod classes;
mod escapes;
mod repetition;
mod tables;

/// The largest count of a counted repetition, and of the product of nested ones, that RE2
/// accepts.
const MAXIMUM_REPEAT: u32 = 1000;

/// Checks that `pattern` is an accepted regular expression (E0F-12.4).
///
/// # Errors
///
/// What makes the pattern unacceptable, in English: a pattern RE2 rejects, or one that holds a
/// form E0F-12.4 refuses (U+0000, `\C`, `\Q`, `\E`, `\<`, `\>`, `\b{`, and inside a character
/// class a `[` that does not start a POSIX class, `&&`, `--` or `~~`).
pub(crate) fn check_pattern(pattern: &str) -> Result<(), String> {
    if pattern.contains('\0') {
        return Err("the pattern holds U+0000".to_owned());
    }
    let mut scanner = Scanner::new(pattern);
    while scanner.position < scanner.characters.len() {
        scanner.step()?;
    }
    scanner.finish()
}

/// What the scanner knows about the group it is in.
#[derive(Debug, Clone, Copy, Default)]
struct Frame {
    /// The largest product of nested counted repetitions in the finished items of the group.
    finished: u32,
    /// The weight of the last item, which a repetition operator applies to; `None` at the
    /// start of the group and after `|`, where an operator has nothing to repeat.
    last: Option<u32>,
}

/// The state of the scan: the characters, the next one, the open groups and whether the last
/// token was a repetition operator.
struct Scanner {
    characters: Vec<char>,
    position: usize,
    frame: Frame,
    open: Vec<Frame>,
    after_repetition: bool,
}

impl Scanner {
    fn new(pattern: &str) -> Self {
        Self {
            characters: pattern.chars().collect(),
            position: 0,
            frame: Frame::default(),
            open: Vec::new(),
            after_repetition: false,
        }
    }

    /// The character at `offset` from the next one.
    fn peek(&self, offset: usize) -> Option<char> {
        self.characters
            .get(self.position.saturating_add(offset))
            .copied()
    }

    /// The characters from `offset` after the next one to the end, empty past the end.
    fn rest_from(&self, offset: usize) -> &[char] {
        self.characters
            .get(self.position.saturating_add(offset)..)
            .unwrap_or_default()
    }

    /// Moves past `count` characters. The position only reads the pattern through `get`, so a
    /// position past its end reads as the end of the pattern.
    fn advance(&mut self, count: usize) {
        self.position = self.position.saturating_add(count);
    }

    /// Reads one token.
    fn step(&mut self) -> Result<(), String> {
        let character = self.peek(0).unwrap_or_default();
        let repeated = matches!(character, '*' | '+' | '?' | '{');
        match character {
            '(' => self.open_group()?,
            ')' => self.close_group()?,
            '|' => {
                self.advance(1);
                self.fold_last();
            }
            '[' => {
                self.advance(1);
                self.character_class()?;
                self.push_item(1);
            }
            '\\' => self.escape()?,
            '*' | '+' | '?' => self.repetition_operator()?,
            '{' => self.counted_repetition()?,
            _ => {
                self.advance(1);
                self.push_item(1);
            }
        }
        // A literal `{` is not a repetition: `counted_repetition` clears the flag for it.
        self.after_repetition = repeated && self.after_repetition;
        Ok(())
    }

    /// A new item of weight `weight` ends the previous one.
    fn push_item(&mut self, weight: u32) {
        self.fold_last();
        self.frame.last = Some(weight);
    }

    /// The last item is finished: nothing can repeat it any more.
    fn fold_last(&mut self) {
        let last = self.frame.last.take().unwrap_or_default();
        self.frame.finished = self.frame.finished.max(last);
    }

    /// `(`, `(?:`, `(?flags:`, `(?flags)` or `(?P<name>`.
    fn open_group(&mut self) -> Result<(), String> {
        self.advance(1);
        if self.peek(0) == Some('?') {
            self.advance(1);
            return self.perl_group();
        }
        self.enter_group();
        Ok(())
    }

    fn enter_group(&mut self) {
        self.open.push(self.frame);
        self.frame = Frame::default();
    }

    /// `)`: the group becomes an item of the enclosing one.
    fn close_group(&mut self) -> Result<(), String> {
        self.advance(1);
        let Some(parent) = self.open.pop() else {
            return Err("the pattern has a `)` that closes no group".to_owned());
        };
        self.fold_last();
        let weight = self.frame.finished.max(1);
        self.frame = parent;
        self.push_item(weight);
        Ok(())
    }

    /// The end of the pattern: every group is closed.
    fn finish(&self) -> Result<(), String> {
        if self.open.is_empty() {
            Ok(())
        } else {
            Err("the pattern has a `(` that is never closed".to_owned())
        }
    }

    /// A group that starts with `(?`, which is read.
    fn perl_group(&mut self) -> Result<(), String> {
        let rest: String = self.rest_from(0).iter().take(3).collect();
        if rest.starts_with(['=', '!']) || rest.starts_with("<=") || rest.starts_with("<!") {
            return Err("RE2 has no lookaround assertion".to_owned());
        }
        if rest.starts_with("P<") {
            self.advance(2);
            return self.named_group();
        }
        if rest.starts_with('<') {
            return Err(
                "a named group is written `(?P<name>…)`; the `(?<name>…)` form is not read by \
                 every target engine"
                    .to_owned(),
            );
        }
        self.flags()
    }

    /// `(?P<name>…)`, after `(?P<`.
    fn named_group(&mut self) -> Result<(), String> {
        let rest = self.rest_from(0);
        let Some(length) = rest.iter().position(|character| *character == '>') else {
            return Err("the name of a group has no closing `>`".to_owned());
        };
        let name = rest.get(..length).unwrap_or_default();
        if name.is_empty()
            || !name
                .iter()
                .all(|character| is_group_name_character(*character))
        {
            return Err(format!(
                "`{}` is not a group name: a name is one or more ASCII letters, digits and \
                 underscores",
                name.iter().collect::<String>()
            ));
        }
        self.advance(length.saturating_add(1));
        self.enter_group();
        Ok(())
    }

    /// `(?flags)` or `(?flags:`, after `(?`: the flags `i`, `m`, `s` and `U`, with at most one
    /// `-` that negates at least one flag.
    fn flags(&mut self) -> Result<(), String> {
        let mut negated = false;
        let mut flag_seen = false;
        loop {
            let character = self.peek(0);
            self.advance(1);
            match character {
                Some('i' | 'm' | 's' | 'U') => flag_seen = true,
                Some('-') if !negated => {
                    negated = true;
                    flag_seen = false;
                }
                Some(end @ (':' | ')')) if !negated || flag_seen => {
                    if end == ':' {
                        self.enter_group();
                    }
                    return Ok(());
                }
                _ => return Err("RE2 reads no such group: the flags are i, m, s and U".to_owned()),
            }
        }
    }
}

/// Whether `character` may be part of a group name: the characters every target engine reads
/// in one.
fn is_group_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

#[cfg(test)]
mod tests;
