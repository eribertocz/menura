//! E5-3.5 and E5-4 for a SQL-form query with a join (SQJ-7.5 to SQJ-7.10).

use super::Rewrites;
use crate::joined::summaries::{select_summary, summary_entry};
use crate::record::RewriteRecord;

impl Rewrites<'_> {
    /// E5-3.5 and E5-4 under SQJ-7.5 to SQJ-7.9: each branch, in branch order, reads the summary
    /// selected for it, if any; each summary considered is recorded with its subject. A special
    /// branch, and any branch of a context or window query, is never considered (SQJ-7.10).
    pub(super) fn use_summaries(&mut self) {
        let prefixes = self.prefixes();
        for index in 0..self.branches.len() {
            let Some(branch) = self.branches.get(index) else {
                continue;
            };
            if branch.special.is_some() || !self.summaries {
                continue;
            }
            let (chosen, records) = select_summary(branch, &self.shared, self.context, &prefixes);
            for record in records {
                self.record_summary(record);
            }
            if let (Some(chosen), Some(slot)) = (chosen, self.branches.get_mut(index)) {
                *slot = chosen;
            }
        }
    }

    /// Records `record`, of E5-3.5, whose subject is the summary considered (SQJ-7.9).
    fn record_summary(&mut self, record: RewriteRecord) {
        self.explanation.extend(summary_entry(&record));
        self.records.push(record);
    }
}
