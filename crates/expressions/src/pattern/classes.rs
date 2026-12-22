//! Character classes `[…]` and `[^…]`: single characters, ranges, POSIX classes, and the
//! Perl and Unicode class escapes.

use super::Scanner;
use super::tables::is_posix_class;

/// Why a `[` inside a class that does not start a POSIX class is refused (E0F-12.4).
const NESTED_CLASS: &str =
    "a `[` inside a character class is a nested class in other engines; write `\\[`";

impl Scanner {
    /// The rest of a character class, after its `[`, through its closing `]`. A `]` right after
    /// `[` or `[^` is a member, as in RE2.
    pub(super) fn character_class(&mut self) -> Result<(), String> {
        if self.peek(0) == Some('^') {
            self.position += 1;
        }
        let mut first = true;
        loop {
            match self.peek(0) {
                None => return Err("a character class has no closing `]`".to_owned()),
                Some(']') if !first => {
                    self.position += 1;
                    return Ok(());
                }
                Some('[') => self.posix_class()?,
                Some('\\') if matches!(self.peek(1), Some('p' | 'P')) => self.unicode_class()?,
                Some('\\') if matches!(self.peek(1), Some('d' | 's' | 'w' | 'D' | 'S' | 'W')) => {
                    self.position += 2;
                }
                Some(_) => self.class_range()?,
            }
            first = false;
        }
    }

    /// `[:name:]` or `[:^name:]` inside a class, at the next character, `[`. Any other `[` in a
    /// class is refused: other engines read it as a nested class (E0F-12.4).
    fn posix_class(&mut self) -> Result<(), String> {
        let nested = Err(NESTED_CLASS.to_owned());
        if self.peek(1) != Some(':') {
            return nested;
        }
        let rest = &self.characters[self.position + 2..];
        let Some(length) = rest
            .windows(2)
            .position(|pair| pair[0] == ':' && pair[1] == ']')
        else {
            return nested;
        };
        let name: String = rest[..length].iter().collect();
        let bare = name.strip_prefix('^').unwrap_or(&name);
        if !is_posix_class(bare) {
            return Err(format!("`[:{name}:]` is not a POSIX class of RE2"));
        }
        self.position += length + 4;
        Ok(())
    }

    /// A member `c` or a range `c-d`, whose end is not lower than its start.
    fn class_range(&mut self) -> Result<(), String> {
        let low = self.class_character()?;
        let is_range = self.peek(0) == Some('-') && self.peek(1).is_some_and(|next| next != ']');
        if !is_range {
            return Ok(());
        }
        self.refuse_set_operation()?;
        self.position += 1;
        let high = self.class_character()?;
        if high < low {
            return Err("a range of a character class ends below its start".to_owned());
        }
        Ok(())
    }

    /// One character of a class, written as itself or as an escape of one character; returns
    /// its code point.
    fn class_character(&mut self) -> Result<u32, String> {
        match self.peek(0) {
            None => Err("a character class has no closing `]`".to_owned()),
            Some('\\') => self.character_escape(),
            Some('[') => Err(NESTED_CLASS.to_owned()),
            Some(character) => {
                self.refuse_set_operation()?;
                self.position += 1;
                Ok(u32::from(character))
            }
        }
    }

    /// Refuses `&&`, `--` and `~~` at the next character: other engines read them as set
    /// operations (E0F-12.4).
    fn refuse_set_operation(&self) -> Result<(), String> {
        match (self.peek(0), self.peek(1)) {
            (Some(first @ ('&' | '-' | '~')), Some(second)) if first == second => Err(format!(
                "`{first}{first}` inside a character class is a set operation in other engines"
            )),
            _ => Ok(()),
        }
    }
}
