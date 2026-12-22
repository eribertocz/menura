//! The context and window metrics of a model and their bases, as E0.d resolves them, as data
//! types only.

use crate::extensions::ExtensionCode;
use crate::extensions::context::Modifier;
use crate::pointer::JsonPointer;
use crate::pointer_positions::PointerPositions;
use crate::read::Location;

/// The context and window metrics of a model whose base and removed fields resolve.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ContextMetrics {
    /// Every context and window metric, in document order.
    pub metrics: Vec<ContextMetric>,
    /// The position of each metric of `metrics` by its pointer, built by
    /// [`Self::indexed`]; [`Self::metric`] reads it.
    pub index: PointerPositions,
}

impl ContextMetrics {
    /// These metrics with [`Self::index`] built from `metrics`, once they are complete and
    /// in their final order.
    #[must_use]
    pub(crate) fn indexed(mut self) -> Self {
        self.index = PointerPositions::of(self.metrics.iter().map(|metric| &metric.pointer));
        self
    }

    /// The context metric at `pointer`, when it is one.
    #[must_use]
    pub(crate) fn metric(&self, pointer: &JsonPointer) -> Option<&ContextMetric> {
        self.index
            .position(pointer)
            .and_then(|position| self.metrics.get(position))
    }
}

/// One context metric (CTX-2), or one window metric (WIN-2), whose modifier is a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContextMetric {
    /// The JSON Pointer of the metric.
    pub pointer: JsonPointer,
    /// Its name as written, for messages.
    pub name: String,
    /// The JSON Pointer of its base: a model metric that is not a context or window metric,
    /// which may be derived (CTX-3.7, CTX-5.1.3, WIN-3.4).
    pub base: JsonPointer,
    /// Its modifier, as E0.c read it.
    pub modifier: Modifier,
    /// Where the diagnostics about the metric are located: the `data` member of its entry of
    /// ours (E0C-2.6).
    pub diagnostic_pointer: JsonPointer,
    /// Where that node starts in the document text.
    pub diagnostic_location: Location,
}

impl ContextMetric {
    /// The code of a problem of its time dimension: `E0C-75` for a window metric (WIN-8),
    /// `E0C-61` for a context metric (CTX-5.1.4).
    #[must_use]
    pub(crate) fn time_dimension_code(&self) -> ExtensionCode {
        if self.modifier.is_window() {
            ExtensionCode::WindowTimeDimension
        } else {
            ExtensionCode::ContextTimeDimension
        }
    }
}
