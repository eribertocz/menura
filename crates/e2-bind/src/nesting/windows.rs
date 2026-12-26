//! The window functions of a block (SQN-6): the block becomes an unaggregated block over the
//! block without them, whose relation computes them (SQN-6.6).
//!
//! The inner block keeps the `FROM`, joins, `WHERE`, `GROUP BY`, `HAVING` and scalar subqueries
//! of the block. Its columns are the items without window functions, each expression the
//! window functions read, the parts that the other items read beside a window function and the
//! hidden `ORDER BY` terms. The outer block returns the items from them and from the window
//! functions, with the `DISTINCT`, `ORDER BY` and `LIMIT` of the block: window functions are
//! evaluated after `HAVING` and before them (SQN-6.2).

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Identifier};
use menura_representations::columns::OutputColumn;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    NestedRelation, QueryDimension, QueryMetric, QueryMetricKind, QueryRelation, QueryTree,
    QueryTreeParts, QueryWindow,
};

use super::raw::terms::{column, key_expression, metric_expression, same, value_kind};
use super::raw::{WINDOWS, added_alias, added_relation, empty_nesting};
use super::types::{VirtualWindow, VirtualWindowArgument};
use crate::walk::{for_each_node_mut, nodes};

/// A block with window functions, rewritten.
pub(super) struct WindowRewrite {
    /// The outer block that replaces it.
    pub(super) tree: QueryTree,
    /// The window functions its relation computes.
    pub(super) windows: Vec<VirtualWindow>,
}

/// The rewrite of `tree` when its block has window functions; `None` otherwise.
pub(super) fn rewritten(tree: &QueryTree) -> Option<WindowRewrite> {
    let nesting = tree.nesting()?;
    if nesting.windows.is_empty() {
        return None;
    }
    let relation = tree.relation()?;
    let alias = added_alias(tree, WINDOWS)?;
    let mut inner = Inner {
        columns: Vec::new(),
        inputs: 0,
        alias: alias.clone(),
        qualifier: nesting.subquery_qualifier.clone(),
    };
    let columns = tree
        .columns()
        .iter()
        .map(|column| inner.outer_column(column))
        .collect::<Option<Vec<_>>>()?;
    let hidden = hidden_columns(tree, &mut inner)?;
    let windows = nesting
        .windows
        .iter()
        .enumerate()
        .map(|(index, window)| inner.window(index.saturating_add(1), window))
        .collect();
    let inner_tree = inner_tree(tree, relation, inner.columns);
    let outer = outer_tree(tree, relation, &alias, inner_tree, columns, hidden);
    Some(WindowRewrite {
        tree: outer,
        windows,
    })
}

/// The columns of the inner block, as they are added.
struct Inner {
    columns: Vec<OutputColumn<QueryDimension, QueryMetric>>,
    /// The number of input columns added so far.
    inputs: usize,
    /// The exposed name of the inner block in the outer one.
    alias: Identifier,
    /// The qualifier of the placeholder references of the block.
    qualifier: String,
}

impl Inner {
    /// The column of the outer block for `column`, a column of the block: a reference to the
    /// same column of the inner block when it reads no window function, otherwise its
    /// expression over window functions and columns of the inner block.
    fn outer_column(
        &mut self,
        written: &OutputColumn<QueryDimension, QueryMetric>,
    ) -> Option<QueryDimension> {
        let (output_name, origin, expression) = match written {
            OutputColumn::Dimension(dimension) => (
                &dimension.output_name,
                &dimension.origin,
                key_expression(dimension),
            ),
            OutputColumn::Metric(metric) => (
                &metric.output_name,
                &metric.origin,
                metric_expression(metric),
            ),
        };
        let expression = match expression {
            Some(expression) if self.reads_window(&expression) => self.split(&expression)?,
            _ => {
                self.columns.push(written.clone());
                Expression::Reference(column(&self.alias, output_name.as_str())?)
            }
        };
        Some(QueryDimension {
            kind: value_kind(&expression),
            output_name: output_name.clone(),
            origin: origin.clone(),
        })
    }

    /// The number of the window function that `expression` stands for, when it is a
    /// placeholder reference `"<qualifier>"."wn"`.
    fn window_number(&self, expression: &Expression) -> Option<usize> {
        let Expression::Reference(reference) = expression else {
            return None;
        };
        let qualifier = reference.qualifier.as_ref()?;
        if !qualifier.is_delimited() || qualifier.text() != self.qualifier {
            return None;
        }
        reference.name.text().strip_prefix('w')?.parse().ok()
    }

    /// Whether `expression` reads a window function.
    fn reads_window(&self, expression: &Expression) -> bool {
        nodes(expression)
            .iter()
            .any(|node| self.window_number(node).is_some())
    }

    /// `expression`, which reads window functions, over columns of the inner block: each
    /// window function its field, each part that reads the block an input column.
    fn split(&mut self, expression: &Expression) -> Option<Expression> {
        let mut split = expression.clone();
        let mut complete = true;
        for_each_node_mut(&mut split, &mut |node| {
            if let Some(number) = self.window_number(node) {
                match column(&self.alias, &window_name(number)) {
                    Some(reference) => *node = Expression::Reference(reference),
                    None => complete = false,
                }
                return false;
            }
            if self.reads_window(node) || !reads_block(node) {
                return true;
            }
            match self.input(node) {
                Some(reference) => *node = reference,
                None => complete = false,
            }
            false
        });
        complete.then_some(split)
    }

    /// The reference, in the outer block, to the column of the inner block that evaluates
    /// `expression`, added when no input column evaluates it yet.
    fn input(&mut self, expression: &Expression) -> Option<Expression> {
        let name = self.input_name(expression);
        Some(Expression::Reference(column(&self.alias, &name)?))
    }

    /// The output name of the input column of the inner block that evaluates `expression`,
    /// added when none does yet.
    fn input_name(&mut self, expression: &Expression) -> String {
        let known = self.columns.iter().find_map(|column| match column {
            OutputColumn::Dimension(dimension)
                if dimension.output_name.as_str().starts_with(INPUT)
                    && key_expression(dimension).is_some_and(|known| same(&known, expression)) =>
            {
                Some(dimension.output_name.as_str().to_owned())
            }
            OutputColumn::Metric(metric)
                if metric.output_name.as_str().starts_with(INPUT)
                    && metric_expression(metric).is_some_and(|known| same(&known, expression)) =>
            {
                Some(metric.output_name.as_str().to_owned())
            }
            _ => None,
        });
        if let Some(name) = known {
            return name;
        }
        self.inputs = self.inputs.saturating_add(1);
        let name = format!("{INPUT}{}", self.inputs);
        let origin = QueryLocation::new("/sql", None);
        let output_name = OutputName::new(&name);
        self.columns.push(if aggregates(expression) {
            OutputColumn::Metric(QueryMetric {
                kind: QueryMetricKind::Inline(expression.clone()),
                output_name,
                origin,
                literal_origins: Vec::new(),
            })
        } else {
            OutputColumn::Dimension(QueryDimension {
                kind: value_kind(expression),
                output_name,
                origin,
            })
        });
        name
    }

    /// The `number`-th window function of the block, `window`, over the fields of the inner
    /// block. A constant in its `PARTITION BY` or `ORDER BY` partitions or orders nothing.
    fn window(&mut self, number: usize, window: &QueryWindow) -> VirtualWindow {
        let arguments = window
            .arguments
            .iter()
            .map(|argument| {
                if reads_block(argument) {
                    VirtualWindowArgument::Field(field(&self.input_name(argument)))
                } else {
                    VirtualWindowArgument::Constant(argument.clone())
                }
            })
            .collect();
        let partition = window
            .partition
            .iter()
            .filter(|expression| reads_block(expression))
            .map(|expression| field(&self.input_name(expression)))
            .collect();
        let order = window
            .order
            .iter()
            .filter(|item| reads_block(&item.expression))
            .map(|item| {
                let name = field(&self.input_name(&item.expression));
                (name, item.direction, item.nulls)
            })
            .collect();
        VirtualWindow {
            field: field(&window_name(number)),
            function: window.function,
            arguments,
            partition,
            order,
            frame: window.frame,
            origin: window.origin.clone(),
        }
    }
}

/// The prefix of the output names of the input columns of an inner block.
const INPUT: &str = "menura.window_input_";

/// The output name of the column of the `number`-th window function of a block.
fn window_name(number: usize) -> String {
    format!("menura.window_{number}")
}

/// The name of the field of a virtual dataset for the output name `name` (E0D-1.1).
fn field(name: &str) -> String {
    normalize_unquoted_identifier(name)
}

/// Whether `expression` reads the block: a field, a value column, a scalar subquery or an
/// aggregate.
fn reads_block(expression: &Expression) -> bool {
    nodes(expression).iter().any(|node| {
        matches!(
            node,
            Expression::Reference(_)
                | Expression::MetricAggregate(_)
                | Expression::Aggregate { .. }
        )
    })
}

/// Whether `expression` has an `AGG(…)` term or an ordinary aggregate.
fn aggregates(expression: &Expression) -> bool {
    nodes(expression).iter().any(|node| {
        matches!(
            node,
            Expression::MetricAggregate(_) | Expression::Aggregate { .. }
        )
    })
}

/// The hidden `ORDER BY` terms of `tree`, made columns of the inner block, and the hidden
/// columns of the outer block that read them.
fn hidden_columns(tree: &QueryTree, inner: &mut Inner) -> Option<Vec<QueryDimension>> {
    let nesting = tree.nesting()?;
    let metrics = nesting.hidden_metrics.iter().map(|metric| {
        (
            OutputColumn::Metric(metric.clone()),
            &metric.output_name,
            &metric.origin,
        )
    });
    let dimensions = nesting.hidden_dimensions.iter().map(|dimension| {
        (
            OutputColumn::Dimension(dimension.clone()),
            &dimension.output_name,
            &dimension.origin,
        )
    });
    metrics
        .chain(dimensions)
        .map(|(column, output_name, origin)| {
            inner.columns.push(column);
            Some(QueryDimension {
                kind: value_kind(&Expression::Reference(super::raw::terms::column(
                    &inner.alias,
                    output_name.as_str(),
                )?)),
                output_name: output_name.clone(),
                origin: origin.clone(),
            })
        })
        .collect()
}

/// The inner block of `tree`, whose first relation is `relation`: its `FROM`, joins, `WHERE`,
/// `GROUP BY`, `HAVING` and scalar subqueries, with the columns `columns`.
fn inner_tree(
    tree: &QueryTree,
    relation: &QueryRelation,
    columns: Vec<OutputColumn<QueryDimension, QueryMetric>>,
) -> QueryTree {
    let mut nesting = tree
        .nesting()
        .cloned()
        .unwrap_or_else(|| empty_nesting(tree));
    nesting.ctes = Vec::new();
    nesting.windows = Vec::new();
    nesting.hidden_metrics = Vec::new();
    nesting.hidden_dimensions = Vec::new();
    nesting.distinct = false;
    let parts = QueryTreeParts {
        filters: tree.filters().to_vec(),
        joins: tree.joins().to_vec(),
        grouping: tree.grouping().cloned(),
        nesting: Some(Box::new(nesting)),
        ..QueryTreeParts::default()
    };
    QueryTree::in_select_order(relation.clone(), columns, tree.time().clone(), parts)
}

/// The outer block that replaces `tree`: `columns` and the hidden columns `hidden` over the
/// inner block `inner`, exposed as `alias`, with the `DISTINCT`, `ORDER BY` and `LIMIT` of
/// `tree`.
fn outer_tree(
    tree: &QueryTree,
    relation: &QueryRelation,
    alias: &Identifier,
    inner: QueryTree,
    columns: Vec<QueryDimension>,
    hidden: Vec<QueryDimension>,
) -> QueryTree {
    let mut nesting = empty_nesting(tree);
    nesting.relations = vec![Some(NestedRelation::Derived(Box::new(inner)))];
    nesting.hidden_dimensions = hidden;
    nesting.unaggregated = true;
    nesting.distinct = tree.nesting().is_some_and(|written| written.distinct);
    let parts = QueryTreeParts {
        order: tree.order().to_vec(),
        limit: tree.limit().cloned(),
        nesting: Some(Box::new(nesting)),
        ..QueryTreeParts::default()
    };
    QueryTree::in_select_order(
        added_relation(relation, alias),
        columns.into_iter().map(OutputColumn::Dimension).collect(),
        tree.time().clone(),
        parts,
    )
}
