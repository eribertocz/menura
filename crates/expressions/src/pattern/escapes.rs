//! Escapes: the ones RE2 reads only outside a character class, the Perl and Unicode classes,
//! and the escapes of one character that it reads everywhere.

use super::Scanner;
use super::tables::is_unicode_class;

/// The largest code point.
const MAXIMUM_CODE_POINT: u32 = 0x10_FFFF;

impl Scanner {
    /// An escape outside a character class, at the next character, `\`.
    pub(super) fn escape(&mut self) -> Result<(), String> {
        let Some(letter) = self.peek(1) else {
            return Err("the pattern ends with `\\`".to_owned());
        };
        match letter {
            'b' if self.peek(2) == Some('{') => {
                Err("`\\b{` is a word boundary in other engines, not in RE2".to_owned())
            }
            'C' => Err("`\\C` matches one byte, not one character".to_owned()),
            'Q' | 'E' => Err("`\\Q…\\E` quoting is not read the same by every engine".to_owned()),
            'b' | 'B' | 'A' | 'z' | 'd' | 's' | 'w' | 'D' | 'S' | 'W' => {
                self.advance(2);
                self.push_item(1);
                Ok(())
            }
            'p' | 'P' => {
                self.unicode_class()?;
                self.push_item(1);
                Ok(())
            }
            _ => {
                self.character_escape()?;
                self.push_item(1);
                Ok(())
            }
        }
    }

    /// `\pN`, `\p{Name}` or `\p{^Name}`, or the same with `P`, at the next character, `\`.
    pub(super) fn unicode_class(&mut self) -> Result<(), String> {
        self.advance(2);
        let name: String = match self.peek(0) {
            None => return Err("`\\p` has no class name".to_owned()),
            Some('{') => {
                let rest = self.rest_from(1);
                let Some(length) = rest.iter().position(|character| *character == '}') else {
                    return Err("the class name of `\\p{` has no closing `}`".to_owned());
                };
                let name = rest.iter().take(length).collect();
                self.advance(length.saturating_add(2));
                name
            }
            Some(letter) => {
                self.advance(1);
                letter.to_string()
            }
        };
        let bare = name.strip_prefix('^').unwrap_or(&name);
        if is_unicode_class(bare) {
            Ok(())
        } else {
            Err(format!(
                "`{bare}` is not a Unicode class of RE2: `Any`, a general category such as `Lu`, \
                 or a script such as `Greek`"
            ))
        }
    }

    /// An escape of one character at the next character, `\`, read as RE2 reads it inside and
    /// outside a character class; returns the code point it stands for.
    pub(super) fn character_escape(&mut self) -> Result<u32, String> {
        let Some(letter) = self.peek(1) else {
            return Err("the pattern ends with `\\`".to_owned());
        };
        self.advance(2);
        match letter {
            '<' | '>' => Err(format!(
                "`\\{letter}` is a word boundary in other engines and a literal `{letter}` in RE2"
            )),
            '0'..='7' => self.octal_escape(letter),
            'x' => self.hexadecimal_escape(),
            'a' => Ok(0x07),
            'f' => Ok(0x0C),
            't' => Ok(0x09),
            'n' => Ok(0x0A),
            'r' => Ok(0x0D),
            'v' => Ok(0x0B),
            _ if letter.is_ascii() && !letter.is_ascii_alphanumeric() => Ok(u32::from(letter)),
            _ => Err(format!("RE2 does not read the escape `\\{letter}`")),
        }
    }

    /// `\0` followed by up to two octal digits, or `\1` to `\7` followed by one or two:
    /// `first` is read, the rest is next. A lone `\1` to `\7` is a back reference, which RE2
    /// does not have.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "at most three octal digits are read, so the value is below 512"
    )]
    fn octal_escape(&mut self, first: char) -> Result<u32, String> {
        let octal = |character: Option<char>| character.and_then(|next| next.to_digit(8));
        if first != '0' && octal(self.peek(0)).is_none() {
            return Err(format!("RE2 has no back reference such as `\\{first}`"));
        }
        let mut value = first.to_digit(8).unwrap_or_default();
        for _ in 0..2 {
            let Some(digit) = octal(self.peek(0)) else {
                break;
            };
            value = value * 8 + digit;
            self.advance(1);
        }
        Ok(value)
    }

    /// `\xHH` with exactly two hexadecimal digits, or `\x{H…}` with one or more, up to
    /// U+10FFFF; `\x` is read.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the value is at most U+10FFFF before each digit is added, so it stays below \
                  2^25; the digit count is at most the pattern length"
    )]
    fn hexadecimal_escape(&mut self) -> Result<u32, String> {
        let hexadecimal = |character: Option<char>| character.and_then(|next| next.to_digit(16));
        if self.peek(0) != Some('{') {
            let (Some(high), Some(low)) = (hexadecimal(self.peek(0)), hexadecimal(self.peek(1)))
            else {
                return Err("`\\x` takes two hexadecimal digits or `{…}`".to_owned());
            };
            self.advance(2);
            return Ok(high * 16 + low);
        }
        self.advance(1);
        let mut value: u32 = 0;
        let mut digits = 0;
        while let Some(digit) = hexadecimal(self.peek(0)) {
            value = value * 16 + digit;
            if value > MAXIMUM_CODE_POINT {
                return Err("`\\x{…}` is over U+10FFFF".to_owned());
            }
            digits += 1;
            self.advance(1);
        }
        if digits == 0 || self.peek(0) != Some('}') {
            return Err("`\\x{` takes one or more hexadecimal digits and `}`".to_owned());
        }
        self.advance(1);
        Ok(value)
    }
}
