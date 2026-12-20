//! The rewrites of E5-3 for a SQL-form query with a join, in their order (SQJ-7), each recorded
//! with its subject (SQJ-6.1, E5-3.8). A summary is never considered for a branch of such a
//! query until SQJ-7.5 is planned (issue #893), so E5-3.5 records nothing.

use std::collections::BTreeSet;

use menura_contracts::types::common::Step;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::expression::{BinaryOperator, Expression, Literal, Reference};
use menura_model::internal_model::{CheckKind, NormalizedName, Relationship};
use menura_representations::bound_query::BoundJoins;
use menura_representations::logical_plan::{Operation, PlanNode};
use menura_representations::names::ColumnPrefix;
use menura_representations::paths::FollowedRelationship;
use menura_representations::query_tree::RelationJoinKind;

pub(crate) use super::branch::Branch;
use super::shared::{JoinPart, SharedRows};
use crate::column_reads::{ColumnNames, add_expression_reads, add_operation_reads};
use crate::context::RewriteContext;
use crate::record::{NodePath, RewriteOutcome, RewriteRecord, RewriteRule, RewriteSubject};

/// The state of the rewrites of one query with a join.
pub(super) struct Rewrites<'input> {
    context: &'input RewriteContext<'input>,
    joins: &'input BoundJoins,
    shared: SharedRows,
    branches: Vec<Branch>,
    records: Vec<RewriteRecord>,
    explanation: Vec<ExplanationEntry>,
}

/// What `finish` returns: the joined rows, the branches, the records and the entries.
type Finished = (
    SharedRows,
    Vec<Branch>,
    Vec<RewriteRecord>,
    Vec<ExplanationEntry>,
);

impl<'input> Rewrites<'input> {
    /// The rewrites of the plan whose joined rows are `shared` and whose branches are
    /// `branches`, in branch order.
    pub(super) fn new(
        context: &'input RewriteContext<'input>,
        joins: &'input BoundJoins,
        shared: SharedRows,
        mut branches: Vec<Branch>,
    ) -> Self {
        for branch in &mut branches {
            branch.relations = measured_relation(branch, &shared).into_iter().collect();
        }
        Self {
            context,
            joins,
            shared,
            branches,
            records: Vec::new(),
            explanation: Vec::new(),
        }
    }

    /// Runs E5-3.1 to E5-3.4, then E5-3.6, in that order.
    pub(super) fn run(&mut self) {
        self.remove_unused_joins();
        self.skip_deduplications();
        self.inner_joins();
        self.merge_scans();
        self.fold_constants();
    }

    /// The rewritten joined rows and branches, with the records and their entries.
    pub(super) fn finish(self) -> Finished {
        (self.shared, self.branches, self.records, self.explanation)
    }

    /// The exposed name of the relation at `position`, as the query writes it.
    fn name(&self, position: usize) -> String {
        self.joins
            .relations
            .get(position)
            .map_or_else(String::new, |relation| relation.written.clone())
    }

    /// Records `rule` for the relation at `position`, applied or rejected with `failed`.
    fn record(&mut self, rule: RewriteRule, position: usize, failed: Option<String>) {
        let reason = match &failed {
            None => applied_condition(rule).to_owned(),
            Some(failed) => format!("condition not met: {failed}"),
        };
        self.explanation.push(ExplanationEntry {
            code: rule.rule_id(),
            step: Step::E5,
            subject: Subject::Relation(self.name(position)),
            decision: if failed.is_none() {
                "applied"
            } else {
                "rejected"
            }
            .to_owned(),
            reason,
        });
        self.records.push(RewriteRecord {
            rule,
            subject: RewriteSubject::Node(NodePath::default()),
            outcome: match failed {
                None => RewriteOutcome::Applied,
                Some(failed_condition) => RewriteOutcome::Rejected { failed_condition },
            },
        });
    }

    /// Whether the relation at `position` is a measured instance of a branch.
    fn is_measured(&self, position: usize) -> bool {
        self.branches
            .iter()
            .any(|branch| branch.relations.contains(&position))
    }

    /// The columns the branches, the `WHERE` filter and the expression dimensions read.
    fn upper_reads(&self) -> ColumnNames {
        let mut reads = ColumnNames::new();
        for branch in &self.branches {
            for key in &branch.keys {
                add_expression_reads(&key.expression, &mut reads);
            }
            let aggregate = branch.plan(&self.shared.base);
            add_operation_reads(aggregate.operation(), &mut reads);
            if let Some(deduplication) = &branch.deduplication {
                for expression in &deduplication.group {
                    add_expression_reads(expression, &mut reads);
                }
                reads.extend(
                    deduplication
                        .identity
                        .iter()
                        .map(|name| name.as_str().to_owned()),
                );
            }
        }
        if let Some((predicate, _)) = &self.shared.filter {
            add_expression_reads(predicate, &mut reads);
        }
        if let Some((computed, _, _)) = &self.shared.computed {
            for dimension in computed {
                add_expression_reads(&dimension.expression, &mut reads);
            }
        }
        reads
    }

    /// E5-3.1 under SQJ-7.1: a `left` join whose relation is not a measured instance and none of
    /// whose columns a dimension, a later `ON` condition, `WHERE` or an identity reads is
    /// removed, the last join first, so a chain of unused joins is removed whole. Joins of other
    /// kinds are never removed, nor recorded (SQJ-7.6).
    fn remove_unused_joins(&mut self) {
        let reads = self.upper_reads();
        let mut removed = Vec::new();
        for index in (0..self.shared.joins.len()).rev() {
            let Some(join) = self.shared.joins.get(index) else {
                continue;
            };
            let mut later = reads.clone();
            for kept in self.shared.joins.iter().skip(index + 1) {
                if let Some(condition) = &kept.condition {
                    add_expression_reads(condition, &mut later);
                }
            }
            let read = join
                .right
                .schema()
                .columns()
                .iter()
                .any(|column| later.contains(column.name.as_str()));
            if join.written_kind == RelationJoinKind::Left
                && !self.is_measured(join.relation)
                && !read
            {
                removed.push(join.relation);
                self.shared.joins.remove(index);
            }
        }
        removed.sort_unstable();
        for relation in removed {
            self.record(RewriteRule::RemoveUnusedJoins, relation, None);
        }
    }

    /// E5-3.2 under SQJ-7.2: the `Deduplicate` of each branch, in branch order.
    fn skip_deduplications(&mut self) {
        for index in 0..self.branches.len() {
            let Some(branch) = self.branches.get(index) else {
                continue;
            };
            let (Some(_), [measured]) = (&branch.deduplication, branch.relations.as_slice()) else {
                continue;
            };
            let measured = *measured;
            let failed = self.deduplication_failure(measured);
            if failed.is_none()
                && let Some(branch) = self.branches.get_mut(index)
            {
                branch.deduplication = None;
            }
            self.record(RewriteRule::SkipDeduplication, measured, failed);
        }
    }

    /// The first condition of SQJ-7.2 that the branch of the measured instance at `measured`
    /// fails; `None` when its `Deduplicate` may be removed.
    fn deduplication_failure(&self, measured: usize) -> Option<String> {
        let name = self.name(measured);
        if self.joins.paddable().get(measured).copied().unwrap_or(true) {
            return Some(format!(
                "the measured relation {name} is not paddable (SQJ-7.2)"
            ));
        }
        for (index, join) in self.shared.joins.iter().enumerate() {
            let joined = self.name(join.relation);
            let followed = match join.relation.cmp(&measured) {
                std::cmp::Ordering::Equal if index != 0 => {
                    return Some(format!(
                        "the join that names {name} is the first join (SQJ-7.2)"
                    ));
                }
                std::cmp::Ordering::Equal => join
                    .relationships
                    .iter()
                    .filter(|followed| followed.joined_is_from && followed.earlier == 0)
                    .find(|followed| self.unique(followed)),
                std::cmp::Ordering::Greater => join
                    .relationships
                    .iter()
                    .filter(|followed| followed.forward)
                    .find(|followed| self.unique(followed)),
                std::cmp::Ordering::Less => None,
            };
            if followed.is_none() {
                return Some(format!(
                    "the join of {joined} follows a relationship with passing `key_uniqueness` \
                     evidence (CAT-7.3) such that the rows of {name} are never repeated \
                     (SQJ-7.2)"
                ));
            }
        }
        None
    }

    /// Whether `followed` has passing `key_uniqueness` evidence (CAT-7.3).
    fn unique(&self, followed: &FollowedRelationship) -> bool {
        self.context
            .evidence
            .holds(CheckKind::KeyUniqueness, &followed.relationship)
    }

    /// E5-3.3 under SQJ-7.3: each `left` join, in text order, that follows a relationship
    /// forward with no other conjunct in its `ON`, when conditions (1) and (3) of E5-3.3a hold.
    fn inner_joins(&mut self) {
        let prefixes = self.prefixes();
        let mut decisions = Vec::new();
        for (index, join) in self.shared.joins.iter().enumerate() {
            if join.kind != RelationJoinKind::Left {
                continue;
            }
            let Some(relationship) = join.relationships.iter().find_map(|followed| {
                let found = self.context.model.relationship(&followed.relationship)?;
                (followed.forward
                    && only_equalities(join, followed, found, &prefixes)
                    && from_columns_are_not_null(found, self.context)
                    && is_bare_scan_of(&join.right, &found.to))
                .then_some(found)
            }) else {
                continue;
            };
            let holds = self
                .context
                .evidence
                .holds(CheckKind::OrphanKeys, &relationship.name);
            decisions.push((index, join.relation, holds));
        }
        for (index, relation, holds) in decisions {
            if holds && let Some(join) = self.shared.joins.get_mut(index) {
                join.kind = RelationJoinKind::Inner;
            }
            let failed = (!holds).then(|| {
                "passing `orphan_keys` evidence for the relationship (CAT-7.3)".to_owned()
            });
            self.record(RewriteRule::InnerJoins, relation, failed);
        }
    }

    /// The prefix of the columns of each relation of `FROM`, by position; `None` for the first.
    fn prefixes(&self) -> Vec<Option<ColumnPrefix>> {
        let mut prefixes = vec![None; self.joins.relations.len()];
        for join in &self.shared.joins {
            if let Some(slot) = prefixes.get_mut(join.relation) {
                *slot = Some(join.right_prefix.clone());
            }
        }
        prefixes
    }

    /// E5-3.4 under SQJ-7.4: two or more branches without a `Deduplicate` are merged into the
    /// first of them, which keeps its position.
    fn merge_scans(&mut self) {
        let merged: Vec<usize> = self
            .branches
            .iter()
            .enumerate()
            .filter(|(_, branch)| branch.deduplication.is_none())
            .map(|(index, _)| index)
            .collect();
        let [first, rest @ ..] = merged.as_slice() else {
            return;
        };
        if rest.is_empty() {
            return;
        }
        let mut taken = Vec::new();
        for index in rest.iter().rev() {
            if *index < self.branches.len() {
                taken.push(self.branches.remove(*index));
            }
        }
        taken.reverse();
        let subject = self
            .branches
            .get(*first)
            .and_then(|branch| branch.relations.first().copied())
            .unwrap_or_default();
        if let Some(target) = self.branches.get_mut(*first) {
            for branch in taken {
                target.components.extend(branch.components);
                target.relations.extend(branch.relations);
            }
        }
        self.record(RewriteRule::MergeScans, subject, None);
    }

    /// E5-3.6: a branch of one measured instance whose row-policy filter is the constant
    /// `FALSE` reads no row.
    fn fold_constants(&mut self) {
        let mut folded = Vec::new();
        for (index, branch) in self.branches.iter().enumerate() {
            let [measured] = branch.relations.as_slice() else {
                continue;
            };
            if visible_rows(&self.shared, *measured).is_some_and(filters_everything) {
                folded.push((index, *measured));
            }
        }
        for (index, measured) in folded {
            if let Some(branch) = self.branches.get_mut(index) {
                branch.folded = true;
            }
            self.record(RewriteRule::FoldConstants, measured, None);
        }
    }
}

/// The position of the measured instance of `branch`: the relation whose `Scan` synthesizes the
/// identity of its `Deduplicate`; `None` for the key branch.
fn measured_relation(branch: &Branch, shared: &SharedRows) -> Option<usize> {
    let identity = branch.deduplication.as_ref()?.identity.first()?;
    let owns = |node: &PlanNode| {
        scan_of(node).is_some_and(|scan| matches!(scan.operation(), Operation::Scan { row_identity: Some(name), .. } if name == identity))
    };
    if owns(&shared.base) {
        return Some(0);
    }
    shared
        .joins
        .iter()
        .find(|join| owns(&join.right))
        .map(|join| join.relation)
}

/// The visible rows of the relation at `position` in `shared`.
fn visible_rows(shared: &SharedRows, position: usize) -> Option<&PlanNode> {
    if position == 0 {
        return Some(&shared.base);
    }
    shared
        .joins
        .iter()
        .find(|join| join.relation == position)
        .map(|join| &join.right)
}

/// The `Scan` under the first input of each node from `node` down.
fn scan_of(node: &PlanNode) -> Option<&PlanNode> {
    let mut current = node;
    loop {
        if matches!(current.operation(), Operation::Scan { .. }) {
            return Some(current);
        }
        current = current.inputs().into_iter().next()?;
    }
}

/// Whether the row-policy `Filter` directly over the `Scan` of `visible` is the constant
/// `FALSE`, alone or as an operand of `AND` (E5-3.6).
fn filters_everything(visible: &PlanNode) -> bool {
    let mut current = visible;
    loop {
        let Some(input) = current.inputs().into_iter().next() else {
            return false;
        };
        if matches!(input.operation(), Operation::Scan { .. }) {
            return matches!(current.operation(), Operation::Filter { predicate, .. } if is_constant_false(predicate));
        }
        current = input;
    }
}

/// Whether `predicate` is the constant `FALSE`, alone or as an operand of `AND`.
fn is_constant_false(predicate: &Expression) -> bool {
    match predicate {
        Expression::Literal(Literal::Boolean(value)) => !value,
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
        } => is_constant_false(left) || is_constant_false(right),
        _ => false,
    }
}

/// Whether the `ON` condition of `join` is exactly the equalities of the column pairs of
/// `relationship`, which it follows as `followed`, with no other conjunct (SQJ-7.3).
fn only_equalities(
    join: &JoinPart,
    followed: &FollowedRelationship,
    relationship: &Relationship,
    prefixes: &[Option<ColumnPrefix>],
) -> bool {
    let Some(condition) = &join.condition else {
        return false;
    };
    let (a, b) = if followed.joined_is_from {
        (join.relation, followed.earlier)
    } else {
        (followed.earlier, join.relation)
    };
    let column = |position: usize, field: &NormalizedName| match prefixes.get(position) {
        Some(Some(prefix)) => prefix.column(field.as_str()).as_str().to_owned(),
        _ => field.as_str().to_owned(),
    };
    let expected: BTreeSet<(String, String)> = relationship
        .from_columns
        .iter()
        .zip(&relationship.to_columns)
        .map(|(from, to)| (column(a, from), column(b, to)))
        .collect();
    let conjuncts = conjuncts(condition);
    conjuncts.len() == expected.len()
        && conjuncts.iter().all(|conjunct| {
            column_equality(conjunct).is_some_and(|(left, right)| {
                expected.contains(&(left.clone(), right.clone()))
                    || expected.contains(&(right, left))
            })
        })
}

/// The top-level `AND` conjuncts of `condition`.
fn conjuncts(condition: &Expression) -> Vec<&Expression> {
    match condition {
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
        } => {
            let mut found = conjuncts(left);
            found.extend(conjuncts(right));
            found
        }
        _ => vec![condition],
    }
}

/// The two columns `conjunct` equates, when it is `x = y` over two column references.
fn column_equality(conjunct: &Expression) -> Option<(String, String)> {
    let Expression::Binary {
        operator: BinaryOperator::Equal,
        left,
        right,
    } = conjunct
    else {
        return None;
    };
    match (left.as_ref(), right.as_ref()) {
        (Expression::Reference(left), Expression::Reference(right)) => {
            Some((left.name.text().to_owned(), right.name.text().to_owned()))
        }
        _ => None,
    }
}

/// Whether every `from_columns` field of `relationship` is a catalog column of its `from`
/// dataset, read as is, that the catalog schema declares `nullable: false` (E5-3.3a (1)).
fn from_columns_are_not_null(relationship: &Relationship, context: &RewriteContext<'_>) -> bool {
    let Some(from) = context.model.dataset(&relationship.from) else {
        return false;
    };
    relationship.from_columns.iter().all(|name| {
        from.field(name).is_some_and(|field| {
            matches!(
                field.expression,
                Some(Expression::Reference(Reference {
                    qualifier: None,
                    ..
                }))
            ) && field.typed.as_ref().is_some_and(|typed| !typed.nullable)
        })
    })
}

/// Whether `node` is a `Scan` of `dataset` with no `Filter` or `SemiJoin` over it: it reads
/// every row of `dataset` for this user (E5-3.3a (3)).
fn is_bare_scan_of(node: &PlanNode, dataset: &NormalizedName) -> bool {
    matches!(node.operation(), Operation::Scan { dataset: scanned, .. } if scanned == dataset)
}

/// The condition of `rule` that held when it was applied to a query with a join.
fn applied_condition(rule: RewriteRule) -> &'static str {
    match rule {
        RewriteRule::RemoveUnusedJoins => {
            "a left join to a relation no dimension, later ON condition, WHERE or identity reads"
        }
        RewriteRule::SkipDeduplication => {
            "the measured relation is not paddable and every join follows a relationship with \
             passing key_uniqueness evidence, so its rows are never repeated"
        }
        RewriteRule::InnerJoins => {
            "the left join follows a relationship forward with no other conjunct, with passing \
             orphan_keys evidence, no NULL value possible in from_columns, and every row of the \
             joined relation visible"
        }
        RewriteRule::MergeScans => {
            "the branches have no Deduplicate and differ only in their components"
        }
        RewriteRule::UseSummary => "the summary holds every condition of E5-3.5",
        RewriteRule::FoldConstants => {
            "the row-policy filter of the measured relation is the constant FALSE"
        }
    }
}
