//! The SQL of a bound parameter: its position, written with the name of its logical type in
//! the dialect at every use, so that the SQL never depends on how an executor binds the value
//! (E6-4.2, E6-4.2c, E6-4.10, E6-7.3).

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::descriptions::Binding;
use serde_json::Value;

use super::ExpressionWriter;
use crate::error::GenerateError;
use crate::parameters::SharedValue;

impl ExpressionWriter<'_, '_> {
    /// Binds `value` as a new parameter of `logical_type` and returns its placeholder.
    ///
    /// # Errors
    ///
    /// [`Self::type_error`] when the dialect has no name for `logical_type`.
    pub fn parameter(
        &mut self,
        logical_type: LogicalType,
        value: Value,
    ) -> Result<String, GenerateError> {
        let name = self.parameter_type(&logical_type, &value)?;
        let position = self.parameters.bind(logical_type, value);
        Ok(self.environment.dialect.placeholder(position, &name))
    }

    /// The placeholder of the parameter of `shared`, bound to `logical_type` and `value` at its
    /// first appearance and reused afterwards.
    ///
    /// # Errors
    ///
    /// As [`Self::parameter`].
    pub fn shared_parameter(
        &mut self,
        shared: SharedValue,
        logical_type: LogicalType,
        value: Value,
    ) -> Result<String, GenerateError> {
        let name = self.parameter_type(&logical_type, &value)?;
        let position = self.parameters.bind_shared(shared, logical_type, value);
        Ok(self.environment.dialect.placeholder(position, &name))
    }

    /// The placeholder of the `text` slot `binding`, which the pipeline binds at run time
    /// (CHK-7.1, CHK-7.2).
    pub(crate) fn slot(&mut self, binding: Binding) -> String {
        let position = self.parameters.bind_slot(binding);
        text_placeholder(self, position)
    }

    /// The placeholder of the `text` parameter of `shared`, bound to `value` at its first
    /// appearance and reused afterwards.
    pub(crate) fn shared_text(&mut self, shared: SharedValue, value: String) -> String {
        let position = self
            .parameters
            .bind_shared(shared, LogicalType::Text, Value::String(value));
        text_placeholder(self, position)
    }

    /// The name of a parameter of `logical_type` holding `value` in the dialect.
    fn parameter_type(
        &self,
        logical_type: &LogicalType,
        value: &Value,
    ) -> Result<String, GenerateError> {
        self.environment
            .dialect
            .parameter_type(logical_type, value)
            .ok_or_else(|| self.type_error(logical_type))
    }
}

/// The placeholder of the `text` parameter at `position`.
fn text_placeholder(writer: &ExpressionWriter<'_, '_>, position: u64) -> String {
    let dialect = writer.environment.dialect;
    dialect.placeholder(position, &dialect.text_type())
}
