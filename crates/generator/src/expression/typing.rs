//! The types the generator needs to write an expression, and the query time zone.

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::descriptions::Binding;
use menura_expressions::typing::{Aggregates, Outcome, Stop, Typed, TypingScope, type_expression};
use menura_model::expression::{Expression, Literal, Reference};

use super::{Columns, ExpressionWriter};
use crate::attribute_types::attribute_logical_type;
use crate::error::{GenerateError, InvariantViolation};
use crate::parameters::SharedValue;

impl ExpressionWriter<'_, '_> {
    /// The query time zone, a `text` parameter (E6-4.2c, E6-7.6). In a statement without query
    /// time settings, an integrity check, it is the `time_zone` slot the pipeline binds
    /// (CHK-7.3).
    pub fn time_zone(&mut self) -> String {
        let Some(time) = self.environment.time else {
            return self.slot(Binding::TimeZone);
        };
        let name = time.time_zone.as_str().to_owned();
        self.shared_text(SharedValue::TimeZone, name)
    }

    /// The logical type of a literal, as E0.f types it (E0F-9.3).
    ///
    /// # Errors
    ///
    /// As [`Self::type_of`].
    pub fn literal_type(&self, literal: &Literal) -> Result<LogicalType, GenerateError> {
        self.type_of(&Expression::Literal(literal.clone()))
    }

    /// The logical type of `expression`, or `None` when it cannot be typed.
    #[must_use]
    pub fn known_type(&self, expression: &Expression) -> Option<LogicalType> {
        self.type_of(expression).ok()
    }

    /// The logical type of `expression`, typed in the scope of the input columns and the
    /// declared attributes.
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::UntypedOperand`] when it cannot be typed.
    pub fn type_of(&self, expression: &Expression) -> Result<LogicalType, GenerateError> {
        let resolve = |reference: &Reference| self.column_type(reference);
        let attributes = |name: &str| -> Outcome<Typed> {
            let declared = self
                .declared_type(name)
                .map_err(|_| Stop::ReportedElsewhere)?;
            Ok(Typed::value(attribute_logical_type(declared), false))
        };
        let scope =
            TypingScope::new(&resolve, Aggregates::Allowed).with_user_attributes(&attributes);
        type_expression(expression, &scope)
            .ok()
            .and_then(|typed| typed.logical().cloned())
            .ok_or_else(|| self.error(InvariantViolation::UntypedOperand))
    }

    /// The type of an input column, or of a catalog column as the catalog declares it (CAT-4).
    fn column_type(&self, reference: &Reference) -> Outcome<Typed> {
        if reference.qualifier.is_some() {
            return Err(Stop::ReportedElsewhere);
        }
        let found = match self.columns {
            Columns::Input(schema) => schema
                .column(reference.name.text())
                .map(|column| Typed::value(column.logical_type.clone(), column.nullable)),
            Columns::Catalog(relation) => relation
                .column(reference.name.text())
                .map(|column| Typed::value(column.logical_type.clone(), column.nullable)),
        };
        found.ok_or(Stop::ReportedElsewhere)
    }
}
