//! A declaration of a modified metric, as data types only: the `context` extension (CTX-2) and
//! the `window` extension (WIN-2), whose metrics E0.d to E0.g check together, each with the
//! codes of its own chapter.

use std::num::NonZeroU64;

use menura_contracts::types::common::Grain;

use crate::extensions::additivity::FieldReference;
use crate::pointer::JsonPointer;
use crate::read::Location;

/// The `context` (CTX-5.1.1, CTX-5.1.2) or `window` (WIN-8.1.1) of one metric whose keys and
/// values hold in E0.c.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContextDeclaration {
    /// The JSON Pointer of the metric that declares it.
    pub metric: JsonPointer,
    /// The JSON Pointer of the `data` member of the metric's entry of ours, where every
    /// diagnostic about the declaration is located (E0C-2.6).
    pub data: JsonPointer,
    /// Where that `data` member starts in the document text.
    pub location: Location,
    /// The value of `base` as written: the name of the metric evaluated in the modified
    /// context or in the window, which E0.d resolves (CTX-5.1.3, WIN-2.1).
    pub base: String,
    /// The modifier.
    pub modifier: Modifier,
}

/// The value of `modifier.type`, with the keys of that type (CTX-2), or a window (WIN-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Modifier {
    /// `period_to_date`: the base from the start of the `grain` period (CTX-3a.1).
    PeriodToDate(TimeModifier),
    /// `prior_period`: the base for the period shifted back `offset` units of `grain`
    /// (CTX-3a.2).
    PriorPeriod {
        /// The time dimension and grain.
        time: TimeModifier,
        /// The number of `grain` units to shift back; always positive (`E0C-62`).
        offset: NonZeroU64,
    },
    /// `share_of_total`: the base divided by the base with `remove` taken out of the grouping
    /// (CTX-3a.3).
    ShareOfTotal(Removed),
    /// A window of the `window` extension (WIN-2).
    Window(Window),
}

impl Modifier {
    /// The time dimension of a `period_to_date` or `prior_period` modifier, or of a window.
    #[must_use]
    pub(crate) fn time_dimension(&self) -> Option<&FieldReference> {
        match self {
            Self::PeriodToDate(time) | Self::PriorPeriod { time, .. } => Some(&time.time_dimension),
            Self::Window(window) => Some(&window.time_dimension),
            Self::ShareOfTotal(_) => None,
        }
    }

    /// Whether it is a window of the `window` extension, whose diagnostics take the codes of
    /// WIN-8 rather than those of CTX-5.
    #[must_use]
    pub(crate) fn is_window(&self) -> bool {
        matches!(self, Self::Window(_))
    }

    /// The metric kind in diagnostic messages: `window` or `context`.
    #[must_use]
    pub(crate) fn kind_name(&self) -> &'static str {
        if self.is_window() {
            "window"
        } else {
            "context"
        }
    }

    /// The fields a `share_of_total` modifier removes, when it lists them.
    #[must_use]
    pub(crate) fn removed_fields(&self) -> &[FieldReference] {
        match self {
            Self::ShareOfTotal(Removed::Fields(fields)) => fields,
            _ => &[],
        }
    }
}

/// The keys `time_dimension` and `grain` of the time modifiers (CTX-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TimeModifier {
    /// The time field, a reference `dataset.field` (CTX-5.1.2).
    pub time_dimension: FieldReference,
    /// The grain of the period.
    pub grain: Grain,
}

/// The value of `remove` of a `share_of_total` modifier (CTX-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Removed {
    /// The string `all`: every dimension is taken out of the grouping.
    All,
    /// A non-empty list of fields without repeats (E0D-1.3).
    Fields(Vec<FieldReference>),
}

/// The `window` of one metric, without its `base` (WIN-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Window {
    /// The time field, a reference `dataset.field` (WIN-2.2, CTX-5.1.2).
    pub time_dimension: FieldReference,
    /// The periods the window holds.
    pub frame: Frame,
}

/// The value of `type` of a window, with the keys of `trailing` (WIN-2.3 to WIN-2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Frame {
    /// `cumulative`: every period up to the row's period.
    Cumulative,
    /// `trailing`: the row's period and the `periods` − 1 periods before it.
    Trailing {
        /// The number of periods; always positive (`E0C-76`).
        periods: NonZeroU64,
        /// The unit of `periods`.
        grain: Grain,
    },
}
