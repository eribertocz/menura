//! The blocks of a SQL-form query with nested queries, ready to bind, and the virtual
//! relations they read (SQN-3, SQN-4.6, SQN-4.8, SQN-5).

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::query::{Direction, NullsOrder};
use menura_model::explanation::ExplanationEntry;
use menura_model::expression::Expression;
use menura_model::internal_model::NormalizedName;
use menura_representations::columns::OutputColumn;
use menura_representations::logical_plan::{SetOperator, WindowFrame, WindowFunction};
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{QueryLimit, QueryTree};

/// A block ready to bind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedBlock {
    /// Its tree, without nesting: its visible columns, then its hidden ones.
    pub tree: QueryTree,
    /// The number of its visible columns.
    pub visible: usize,
    /// Its `HAVING` condition, over the output names of the tree (SQN-4.3).
    pub having: Option<HavingFilter>,
    /// The `LIMIT` of a nested query, which E4 applies after the order the tree states, with
    /// the tie-breakers of SQN-4.7; the tree itself has no `LIMIT` then (SQN-2.7).
    pub nested_limit: Option<QueryLimit>,
    /// Whether the block is unaggregated: one row per row of its `FROM` (SQN-4.4).
    pub unaggregated: bool,
    /// Whether the block is `SELECT DISTINCT`: E4 keeps one row of each set of equal rows of
    /// its visible columns, before its order and limit (SQN-5.4).
    pub distinct: bool,
    /// The virtual relations it reads, in query order.
    pub relations: Vec<VirtualRelation>,
    /// Its `SQN-3.3` explanation entries, in query order.
    pub entries: Vec<ExplanationEntry>,
}

/// The `HAVING` condition of a block, whose references name output columns of its tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HavingFilter {
    /// The condition.
    pub predicate: Expression,
    /// Where `HAVING` is written.
    pub origin: QueryLocation,
}

/// A value query or a scalar subquery that a block reads as a dataset of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualRelation {
    /// The name of the virtual dataset.
    pub dataset: NormalizedName,
    /// What the relation is.
    pub kind: VirtualKind,
    /// Its block.
    pub block: NestedBlock,
    /// The metrics of the virtual dataset, which the block that reads it evaluates with
    /// `AGG(…)`: the ordinary aggregates of that block (SQN-4.1); empty otherwise.
    pub metrics: Vec<VirtualMetric>,
}

/// A metric of a virtual dataset: one ordinary aggregate over its fields (SQN-4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualMetric {
    /// Its name, as a model normalizes it (E0D-1.1).
    pub name: String,
    /// Its expression: one aggregate call whose references name fields of the dataset.
    pub expression: Expression,
}

impl VirtualRelation {
    /// The name of each field of the virtual dataset, in output order: the upper-case mapping
    /// of the output name of each visible column of its block (E0D-1.1).
    #[must_use]
    pub fn field_names(&self) -> Vec<NormalizedName> {
        self.block
            .tree
            .columns()
            .iter()
            .take(self.block.visible)
            .map(|column| {
                let name = match column {
                    OutputColumn::Dimension(dimension) => &dimension.output_name,
                    OutputColumn::Metric(metric) => &metric.output_name,
                };
                NormalizedName::new(&normalize_unquoted_identifier(name.as_str()))
            })
            .chain(self.window_fields())
            .collect()
    }

    /// The names of the fields of its window functions (SQN-6.6); none for a relation of
    /// another kind.
    fn window_fields(&self) -> Vec<NormalizedName> {
        match &self.kind {
            VirtualKind::Windows(windows) => windows
                .iter()
                .map(|window| NormalizedName::new(&window.field))
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// What a virtual relation is, which names the subjects inside it (SQN-7.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualKind {
    /// A reference to a value CTE, with the CTE name as written.
    Cte(String),
    /// A derived table, with its alias as written.
    Derived(String),
    /// A scalar subquery, numbered from 1 in text order in its block, with its correlation
    /// keys as written (SQN-3.5).
    Subquery {
        /// Its number.
        number: usize,
        /// Its correlation keys.
        keys: Vec<String>,
    },
    /// A set operation (SQN-5): the block of the relation is its left operand, whose output
    /// names it has (SQN-5.2).
    SetOperation(Box<SetOperationRelation>),
    /// A query the compiler adds to plan the ordinary aggregates of a block (SQN-4.5): its
    /// subjects are those of the block.
    Values,
    /// The rows the ordinary aggregates of a block read, which the compiler adds to plan them
    /// (SQN-4.5): its subjects are those of the block, and it never reads a summary, because a
    /// summary row stands for several base rows (SQN-7.1).
    RawRows,
    /// The block without its window functions, which the compiler adds to compute them
    /// (SQN-6.6): its subjects are those of the block, and its dataset has a field for each
    /// window function, after the columns of its query.
    Windows(Vec<VirtualWindow>),
}

/// A window function computed over the rows of a virtual relation (SQN-6.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualWindow {
    /// The name of the field it adds, as a model normalizes it.
    pub field: String,
    /// The function.
    pub function: WindowFunction,
    /// Its arguments, in order.
    pub arguments: Vec<VirtualWindowArgument>,
    /// The fields of its `PARTITION BY`, in order.
    pub partition: Vec<String>,
    /// The fields of its `ORDER BY`, in order, each with its direction and the placement of
    /// NULLs (SQN-6.4).
    pub order: Vec<(String, Direction, NullsOrder)>,
    /// Its frame; `None` for the default of standard SQL (SQN-6.3).
    pub frame: Option<WindowFrame>,
    /// Where its function name is written.
    pub origin: QueryLocation,
}

/// An argument of a window function over a virtual relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualWindowArgument {
    /// A field of the relation.
    Field(String),
    /// An expression that reads nothing, such as a literal.
    Constant(Expression),
}

/// The operator and the right operand of a set operation read as a virtual relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetOperationRelation {
    /// Its operator.
    pub operator: SetOperator,
    /// Whether it is the `ALL` form.
    pub all: bool,
    /// Its right operand.
    pub right: NestedBlock,
    /// Where its operator is written.
    pub origin: QueryLocation,
}

impl VirtualKind {
    /// The prefix of the subjects inside the relation (SQN-7.4).
    #[must_use]
    pub fn path(&self) -> String {
        match self {
            Self::Cte(name) => format!("cte:{name}/"),
            Self::Derived(alias) => format!("derived:{alias}/"),
            Self::Subquery { number, .. } => format!("subquery:{number}/"),
            Self::SetOperation(_) | Self::Values | Self::RawRows | Self::Windows(_) => {
                String::new()
            }
        }
    }
}

/// A SQL-form query with nested queries, prepared for binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedQuery {
    /// The block of each value CTE, in text order, bound once for its errors and its
    /// authorization whether or not a query reads it (SQN-3.1, SQN-3.7).
    pub ctes: Vec<NestedBlock>,
    /// The top-level query.
    pub top: NestedBlock,
}
