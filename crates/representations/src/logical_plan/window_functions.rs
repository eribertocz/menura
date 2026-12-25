//! The values a `WindowFunctions` node carries (E4-3.21, SQN-6).

use menura_model::expression::Expression;

use super::items::SortItem;
use crate::names::ColumnName;

/// One window function of a `WindowFunctions` node: what it computes, over which partition, in
/// which order and frame, and the column it adds (SQN-6.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowFunctionColumn {
    /// The column it adds.
    pub name: ColumnName,
    /// The function.
    pub function: WindowFunction,
    /// Its arguments, each a column of the input: `x` for the offset, value and aggregate
    /// functions, then the `default` of `LAG` and `LEAD` when written; none otherwise.
    pub arguments: Vec<Expression>,
    /// The columns of `PARTITION BY`, in order; empty for one partition.
    pub partition: Vec<ColumnName>,
    /// The columns of its `ORDER BY`, each with its direction and NULL placement (SQN-6.4).
    pub order: Vec<SortItem>,
    /// The frame, when written; `None` for the default frame of standard SQL (SQN-6.3).
    pub frame: Option<WindowFrame>,
}

/// A window function of SQN-6.1; `n` and `offset` are positive integer literals of at most
/// 2^31 − 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFunction {
    /// `ROW_NUMBER()`.
    RowNumber,
    /// `RANK()`.
    Rank,
    /// `DENSE_RANK()`.
    DenseRank,
    /// `NTILE(n)`.
    Ntile(u32),
    /// `PERCENT_RANK()`.
    PercentRank,
    /// `CUME_DIST()`.
    CumeDist,
    /// `LAG(x[, offset[, default]])`, with its offset (1 when not written).
    Lag(u32),
    /// `LEAD(x[, offset[, default]])`, with its offset (1 when not written).
    Lead(u32),
    /// `FIRST_VALUE(x)`.
    FirstValue,
    /// `LAST_VALUE(x)`.
    LastValue,
    /// `NTH_VALUE(x, n)`.
    NthValue(u32),
    /// `SUM(x)`.
    Sum,
    /// `COUNT(x)`.
    Count,
    /// `COUNT(*)`.
    CountRows,
    /// `AVG(x)`.
    Avg,
    /// `MIN(x)`.
    Min,
    /// `MAX(x)`.
    Max,
}

impl WindowFunction {
    /// Whether the function ranks rows or reads another row by its offset: no frame applies to
    /// it (SQN-6.3).
    #[must_use]
    pub fn ignores_frame(self) -> bool {
        matches!(
            self,
            Self::RowNumber
                | Self::Rank
                | Self::DenseRank
                | Self::Ntile(_)
                | Self::PercentRank
                | Self::CumeDist
                | Self::Lag(_)
                | Self::Lead(_)
        )
    }
}

/// A window frame of SQN-6.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFrame {
    /// `ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW`.
    RowsToCurrent,
    /// `ROWS BETWEEN n PRECEDING AND CURRENT ROW`.
    RowsPrecedingToCurrent(u32),
    /// `ROWS BETWEEN n PRECEDING AND m FOLLOWING`.
    RowsPrecedingToFollowing(u32, u32),
    /// `RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW`.
    RangeToCurrent,
}
