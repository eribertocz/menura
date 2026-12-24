//! Writes one expression of a plan node: the walk of the expression tree, its parameters and
//! its column references are the same in every dialect; the dialect spells each construct.

mod attributes;
mod division;
mod placeholders;
mod typing;

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{AggregateCall, Expression, Literal, Reference};
use menura_model::internal_model::InternalModel;
use menura_representations::logical_plan::{OutputSchema, Recomposition};
use menura_representations::origin::Origin;
use menura_representations::time::QueryTime;
use menura_security::AdmittedSecurityContext;

use menura_representations::catalog_index::IndexedRelation;

use crate::catalog_index::CatalogView;
use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::parameters::Parameters;
use crate::values::literal_value;
pub(crate) use division::ZeroDivisor;

/// What every expression of a statement may read: the dialect, the catalog schema, the model,
/// the security context and the time settings of the query.
pub struct Environment<'input> {
    /// The dialect that spells the SQL.
    pub(crate) dialect: &'input dyn Dialect,
    /// The admitted catalog schema, for the columns of each dataset `source`.
    pub(crate) catalog: CatalogView<'input>,
    /// The internal model, for attribute declarations.
    pub(crate) model: &'input InternalModel,
    /// The admitted security context, for attribute values; `None` for a statement that no
    /// user runs, such as an integrity check (CHK-2.2).
    pub(crate) security: Option<&'input AdmittedSecurityContext>,
    /// The query `time_zone` (E6-5.2, E6-7.6) and its reference time (E0F-2.3); `None` for a
    /// statement that is not a query, such as an integrity check.
    pub(crate) time: Option<&'input QueryTime>,
}

impl<'input> Environment<'input> {
    /// The internal model.
    #[must_use]
    pub fn model(&self) -> &'input InternalModel {
        self.model
    }

    /// The query `time_zone` and reference time; `None` for a statement that is not a query.
    #[must_use]
    pub fn time(&self) -> Option<&'input QueryTime> {
        self.time
    }
}

/// Whether the literals of a node are query values or model constants (E6-4.2, E6-4.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Literals {
    /// A node whose origin is the query: every literal is a bound parameter, except `NULL`.
    Bound,
    /// A node whose origin is the model: literals are written in the SQL.
    Written,
    /// The shifted bounds of a `prior_period` range (E4-8.4, E6-4.14): the `date` literals
    /// are the query's dates, bound parameters, and every other literal is an amount of the
    /// shift, a model constant written in the SQL (E6-4.11).
    QueryDates,
}

impl Literals {
    /// The literal rule of a node that comes from `origin`.
    pub(crate) fn of(origin: &Origin) -> Self {
        match origin {
            Origin::Query(_) => Self::Bound,
            Origin::Model(_) => Self::Written,
        }
    }
}

/// What an unqualified reference names.
#[derive(Debug, Clone, Copy)]
pub enum Columns<'input> {
    /// A column of the input node.
    Input(&'input OutputSchema),
    /// A column of the catalog relation of the dataset `source`, in a field expression.
    Catalog(IndexedRelation<'input>),
}

/// Writes the expressions of one plan node; the dialect spells each construct through it.
pub struct ExpressionWriter<'input, 'statement> {
    environment: &'input Environment<'input>,
    literals: Literals,
    columns: Columns<'input>,
    origin: &'input Origin,
    parameters: &'statement mut Parameters,
    /// What its divisions yield for a zero divisor (E6-4.6, E6-4.6a).
    zero_divisor: ZeroDivisor<'input>,
}

impl<'input, 'statement> ExpressionWriter<'input, 'statement> {
    /// A writer for the node from `origin`, whose references name `columns`; its divisions
    /// yield NULL for a zero divisor (E6-4.6).
    pub(crate) fn new(
        environment: &'input Environment<'input>,
        columns: Columns<'input>,
        origin: &'input Origin,
        parameters: &'statement mut Parameters,
    ) -> Self {
        Self {
            environment,
            literals: Literals::of(origin),
            columns,
            origin,
            parameters,
            zero_divisor: ZeroDivisor::Null,
        }
    }

    /// The writer with the literal rule of shifted bounds: only `date` literals are bound
    /// ([`Literals::QueryDates`]).
    pub(crate) fn binding_dates_only(mut self) -> Self {
        self.literals = Literals::QueryDates;
        self
    }

    /// The writer that writes every literal in the SQL ([`Literals::Written`]): for the `keep`
    /// integers of the `Filter` over a `Rank`, which are already validated (E6-4.11, RNK-7.2).
    pub(crate) fn writing_literals(mut self) -> Self {
        self.literals = Literals::Written;
        self
    }

    /// The dialect that spells the SQL.
    #[must_use]
    pub fn dialect(&self) -> &'input dyn Dialect {
        self.environment.dialect
    }

    /// What the expressions of the statement may read.
    #[must_use]
    pub fn environment(&self) -> &'input Environment<'input> {
        self.environment
    }

    /// Whether the literals of the node are query values or model constants.
    #[must_use]
    pub fn literals(&self) -> Literals {
        self.literals
    }

    /// Notes that the SQL writes a literal (E6-4.11, PLN-9.3).
    pub fn note_inlined(&mut self) {
        self.parameters.note_inlined();
    }

    /// The SQL of the aggregate `call` with its `filter`, as the dialect spells it.
    pub(crate) fn aggregate_call(
        &mut self,
        call: &AggregateCall,
        filter: Option<&Expression>,
    ) -> Result<String, GenerateError> {
        let dialect = self.environment.dialect;
        dialect.aggregate(self, call, filter)
    }

    /// The SQL of a recomposed component (SUM-3.1, E6-4.15), as the dialect spells it.
    pub(crate) fn recomposed_call(
        &mut self,
        call: &AggregateCall,
        filter: Option<&Expression>,
        recomposition: &Recomposition,
    ) -> Result<String, GenerateError> {
        let dialect = self.environment.dialect;
        dialect.recomposed(self, call, filter, recomposition)
    }

    /// The SQL of `expression`, binding its parameters in the order they appear in it.
    ///
    /// # Errors
    ///
    /// A [`GenerateError`] when the expression breaks the contract of the stages before E6, or
    /// needs a value the dialect cannot express (E6-7.12).
    pub fn write(&mut self, expression: &Expression) -> Result<String, GenerateError> {
        let comparison = self.parameters.enter_expression(expression);
        let written = self.write_node(expression);
        self.parameters.leave_expression(comparison);
        written
    }

    /// The SQL of `expression`, without noting it in the comparison trace.
    fn write_node(&mut self, expression: &Expression) -> Result<String, GenerateError> {
        let dialect = self.environment.dialect;
        match expression {
            Expression::Literal(literal) => self.literal(literal),
            Expression::Reference(reference) => self.reference(reference),
            Expression::UserAttribute(name) => self.scalar_attribute(name),
            Expression::Unary { operator, operand } => {
                dialect.unary(self, expression, *operator, operand)
            }
            Expression::Binary {
                operator,
                left,
                right,
            } => dialect.binary(self, expression, *operator, left, right),
            Expression::IsNull { operand, negated } => dialect.is_null(self, operand, *negated),
            Expression::IsDistinctFrom {
                left,
                right,
                negated,
            } => dialect.is_distinct_from(self, left, right, *negated),
            Expression::InList {
                operand,
                list,
                negated,
            } => dialect.in_list(self, operand, list, *negated),
            Expression::Between {
                operand,
                low,
                high,
                negated,
            } => dialect.between(self, operand, low, high, *negated),
            Expression::Case {
                operand,
                branches,
                otherwise,
            } => dialect.case(self, operand.as_deref(), branches, otherwise.as_deref()),
            _ => self.write_call(expression),
        }
    }

    /// The SQL of a conversion, a function call or a value of the reference time.
    fn write_call(&mut self, expression: &Expression) -> Result<String, GenerateError> {
        let dialect = self.environment.dialect;
        match expression {
            Expression::Cast { operand, target } => dialect.cast_expression(self, operand, *target),
            Expression::DateTrunc { unit, operand } => dialect.date_trunc(self, *unit, operand),
            Expression::Like {
                operand,
                pattern,
                case,
                negated,
            } => dialect.like(self, operand, pattern, *case, *negated),
            Expression::Extract { part, operand } => {
                dialect.extract(self, expression, *part, operand)
            }
            Expression::DateAdd {
                unit,
                amount,
                operand,
            } => dialect.date_add(self, expression, *unit, amount, operand),
            Expression::DateDiff { unit, start, end } => {
                dialect.date_diff(self, expression, *unit, start, end)
            }
            Expression::Function {
                function,
                arguments,
            } => dialect.function(self, expression, *function, arguments),
            Expression::CurrentDate => dialect.current_date(self),
            Expression::CurrentTime | Expression::CurrentTimestamp => {
                dialect.current_instant(self, expression)
            }
            Expression::Aggregate { call, filter } => {
                dialect.aggregate(self, call, filter.as_deref())
            }
            // `MetricAggregate` is outside the 0.3.0 slice (VS-1).
            _ => Err(self.error(InvariantViolation::ExpressionOutsideSlice)),
        }
    }

    /// The SQL of `expression` as an operand: between parentheses when it is an operator.
    ///
    /// # Errors
    ///
    /// As [`Self::write`].
    pub fn operand(&mut self, expression: &Expression) -> Result<String, GenerateError> {
        let text = self.write(expression)?;
        let compound = matches!(
            expression,
            Expression::Unary { .. }
                | Expression::Binary { .. }
                | Expression::IsNull { .. }
                | Expression::IsDistinctFrom { .. }
                | Expression::InList { .. }
                | Expression::Between { .. }
                | Expression::Like { .. }
        );
        Ok(if compound { parenthesized(&text) } else { text })
    }

    fn literal(&mut self, literal: &Literal) -> Result<String, GenerateError> {
        let written = match self.literals {
            Literals::Bound => false,
            Literals::Written => true,
            Literals::QueryDates => !matches!(literal, Literal::Date(_)),
        };
        if written || *literal == Literal::Null {
            self.parameters.note_inlined();
            return self
                .environment
                .dialect
                .literal(literal)
                .ok_or_else(|| self.inexpressible());
        }
        let logical_type = self.literal_type(literal)?;
        let value =
            literal_value(literal).ok_or_else(|| self.error(InvariantViolation::NonFiniteFloat))?;
        self.parameter(logical_type, value)
    }

    /// An input column by its name, or a catalog column as the catalog spells it (PLN-2.2).
    fn reference(&self, reference: &Reference) -> Result<String, GenerateError> {
        if reference.qualifier.is_some() {
            return Err(self.error(InvariantViolation::QualifiedReference));
        }
        let name = reference.name.text();
        let known = match self.columns {
            Columns::Input(schema) => schema.column(name).map(|_| name.to_owned()),
            Columns::Catalog(relation) => relation
                .column(reference.name.text())
                .map(|column| column.name.clone()),
        };
        known
            .map(|name| quote(&name))
            .ok_or_else(|| self.error(InvariantViolation::UnknownColumn))
    }

    /// The error `violation` in this node.
    #[must_use]
    pub fn error(&self, violation: InvariantViolation) -> GenerateError {
        GenerateError::new(violation, self.origin)
    }

    /// The error of a value of `logical_type` without a type in the dialect: `E6-01` at this
    /// node when the dialect cannot express it (E6-7.12), which the check before any SQL
    /// reports first; an internal error otherwise, such as for `unsupported`.
    #[must_use]
    pub fn type_error(&self, logical_type: &LogicalType) -> GenerateError {
        if self.environment.dialect.is_inexpressible(logical_type) {
            self.inexpressible()
        } else {
            self.error(InvariantViolation::UnsupportedType)
        }
    }

    /// `E6-01` at this node (E6-7.12).
    #[must_use]
    pub fn inexpressible(&self) -> GenerateError {
        GenerateError::InexpressibleType {
            origin: self.origin.clone(),
            subject: None,
        }
    }
}

/// `(text)`.
#[must_use]
pub fn parenthesized(text: &str) -> String {
    format!("({text})")
}
