//! Repetition operators: `*`, `+`, `?` and the counted `{n}`, `{n,}` and `{n,m}`, each
//! optionally followed by the non-greedy `?`.

use super::{MAXIMUM_REPEAT, Scanner};

/// The counts of `{min}`, `{min,}` (no maximum) or `{min,max}`.
struct Counts {
    minimum: u32,
    maximum: Option<u32>,
}

impl Scanner {
    /// `*`, `+` or `?`, which repeat the last item.
    pub(super) fn repetition_operator(&mut self) -> Result<(), String> {
        self.advance(1);
        self.repeat(1)
    }

    /// `{`: a counted repetition when it is well formed, a literal `{` otherwise, as RE2 reads
    /// it.
    pub(super) fn counted_repetition(&mut self) -> Result<(), String> {
        let Some((counts, length)) = self.counts() else {
            self.advance(1);
            self.push_item(1);
            self.after_repetition = false;
            return Ok(());
        };
        self.advance(length);
        let too_large = counts.minimum > MAXIMUM_REPEAT
            || counts
                .maximum
                .is_some_and(|maximum| maximum > MAXIMUM_REPEAT || maximum < counts.minimum);
        if too_large {
            return Err(format!(
                "a counted repetition has a count over {MAXIMUM_REPEAT} or a maximum below its \
                 minimum"
            ));
        }
        self.repeat(counts.maximum.unwrap_or(counts.minimum))
    }

    /// Repeats the last item, whose weight is multiplied by `count` when it is not 0, after the
    /// optional non-greedy `?`.
    fn repeat(&mut self, count: u32) -> Result<(), String> {
        if self.peek(0) == Some('?') {
            self.advance(1);
        }
        if self.after_repetition {
            return Err("RE2 does not accept two repetition operators in a row".to_owned());
        }
        let Some(weight) = self.frame.last else {
            return Err("a repetition operator has nothing to repeat".to_owned());
        };
        let weight = if count == 0 {
            weight
        } else {
            weight.saturating_mul(count)
        };
        if weight > MAXIMUM_REPEAT {
            return Err(format!(
                "nested counted repetitions repeat more than {MAXIMUM_REPEAT} times"
            ));
        }
        self.frame.last = Some(weight);
        self.after_repetition = true;
        Ok(())
    }

    /// The counts of a well-formed `{…}` at the next character, and the characters it takes;
    /// `None` when RE2 reads the `{` as a literal.
    fn counts(&self) -> Option<(Counts, usize)> {
        let mut offset = 1;
        let minimum = self.integer(&mut offset)?;
        let maximum = if self.peek(offset) == Some(',') {
            offset = offset.saturating_add(1);
            if self.peek(offset) == Some('}') {
                None
            } else {
                Some(self.integer(&mut offset)?)
            }
        } else {
            Some(minimum)
        };
        (self.peek(offset) == Some('}'))
            .then_some((Counts { minimum, maximum }, offset.saturating_add(1)))
    }

    /// The decimal integer at `offset`, which moves past it; `None`, as in RE2, when there is
    /// none, when it has a leading zero, or when it has more digits than RE2 reads.
    fn integer(&self, offset: &mut usize) -> Option<u32> {
        let first = self.peek(*offset)?.to_digit(10)?;
        if first == 0
            && self
                .peek(offset.saturating_add(1))
                .is_some_and(|next| next.is_ascii_digit())
        {
            return None;
        }
        let mut value: u32 = 0;
        while let Some(digit) = self.peek(*offset).and_then(|next| next.to_digit(10)) {
            if value >= 100_000_000 {
                return None;
            }
            value = value.checked_mul(10)?.checked_add(digit)?;
            *offset = offset.saturating_add(1);
        }
        Some(value)
    }
}
