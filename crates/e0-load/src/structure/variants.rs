//! The compiled variant of every expression of the selected model (E0B-3.3, E0B-3.4, section
//! 4.5).

use menura_contracts::types::audit_record::OssieFormat;

use super::datatype::declared_datatype;
use super::diagnostic::{StructureCode, StructureDiagnostic};
use super::output::{CompiledVariant, ElementExpression, ElementKind};
use crate::nodes::{items, member, text};
use crate::pointer::JsonPointer;
use crate::read::Node;

/// The dialect that is compiled.
const ANSI_SQL: &str = "ANSI_SQL";

/// The expressions of every field and metric of `model`, with their warnings.
pub(crate) struct Variants<'document> {
    pub(crate) expressions: Vec<ElementExpression<'document>>,
    pub(crate) warnings: Vec<StructureDiagnostic>,
    /// The key of the list of dialect variants of an expression in the format read.
    dialects_key: &'static str,
    /// The format read.
    format: OssieFormat,
}

/// The key of the list of dialect variants of an expression: `dialects` in 0.1.1, and
/// `nonportable_dialects` in the development line, read as 0.1.1 reads `dialects` (section
/// 4.5).
fn dialects_key(format: OssieFormat) -> &'static str {
    match format {
        OssieFormat::Release => "dialects",
        OssieFormat::Development | _ => "nonportable_dialects",
    }
}

/// Picks the compiled variant of every field and metric of a structurally valid `model` of
/// `format`, located at `pointer`: each dataset's fields, then its dataset-scoped metrics
/// (development format), then the model metrics. The caller sorts the expressions and the
/// warnings.
pub(crate) fn pick_variants<'document>(
    model: &'document Node,
    pointer: &JsonPointer,
    format: OssieFormat,
) -> Variants<'document> {
    let mut variants = Variants {
        expressions: Vec::new(),
        warnings: Vec::new(),
        dialects_key: dialects_key(format),
        format,
    };
    let dataset_list = pointer.member("datasets");
    for (index, dataset) in items(member(model, "datasets")) {
        let dataset_pointer = dataset_list.item(index);
        for (list, kind) in [
            ("fields", ElementKind::Field),
            ("metrics", ElementKind::DatasetMetric),
        ] {
            let list_pointer = dataset_pointer.member(list);
            for (element_index, element) in items(member(dataset, list)) {
                variants.add(kind, element, list_pointer.item(element_index));
            }
        }
    }
    let metrics_pointer = pointer.member("metrics");
    for (index, metric) in items(member(model, "metrics")) {
        variants.add(ElementKind::Metric, metric, metrics_pointer.item(index));
    }
    variants
}

impl<'document> Variants<'document> {
    fn add(&mut self, kind: ElementKind, element: &'document Node, pointer: JsonPointer) {
        let Some(expression) = member(element, "expression") else {
            return;
        };
        let expression_pointer = pointer.member("expression");
        let ansi_sql = self.dialect_variants(expression, &expression_pointer);
        let variant = if let Some(sql) = text(member(expression, "sql")) {
            CompiledVariant::OssieSql2026(sql)
        } else if let [(sql, entry)] = ansi_sql.as_slice() {
            self.deprecated_entry(entry);
            CompiledVariant::AnsiSql(sql)
        } else {
            self.warnings.push(StructureDiagnostic {
                code: StructureCode::NoSingleAnsiSql,
                pointer: expression_pointer,
                location: expression.location,
                message: format!(
                    "the expression has {} ANSI_SQL variants instead of one; the element is unusable",
                    ansi_sql.len()
                ),
            });
            CompiledVariant::Unusable
        };
        let (datatype, warning) = declared_datatype(element, &pointer);
        self.warnings.extend(warning);
        self.expressions.push(ElementExpression {
            kind,
            pointer,
            variant,
            datatype,
        });
    }

    /// The `W0B-04` of a development-line expression compiled from its single `ANSI_SQL` entry
    /// of `nonportable_dialects`, located at that entry (DEV-12, CON-6.2). A 0.1.1 expression
    /// is always compiled from its `ANSI_SQL` variant, with no warning (E0B-3.3).
    fn deprecated_entry(&mut self, (pointer, node): &(JsonPointer, &'document Node)) {
        if self.format == OssieFormat::Development {
            self.warnings.push(StructureDiagnostic {
                code: StructureCode::DeprecatedDialectEntry,
                pointer: pointer.clone(),
                location: node.location,
                message: "an ANSI_SQL entry of nonportable_dialects compiled in place of the \
                          missing `sql` is deprecated and opaque from 2.0.0; write the expression \
                          in `sql`"
                    .to_owned(),
            });
        }
    }

    /// The text of every `ANSI_SQL` variant of `expression`, with the pointer and node of its
    /// entry, and a `W0B-01` warning for each variant in another dialect.
    fn dialect_variants(
        &mut self,
        expression: &'document Node,
        expression_pointer: &JsonPointer,
    ) -> Vec<(&'document str, (JsonPointer, &'document Node))> {
        let dialects_pointer = expression_pointer.member(self.dialects_key);
        let mut ansi_sql = Vec::new();
        for (index, variant) in items(member(expression, self.dialects_key)) {
            match (
                text(member(variant, "dialect")),
                text(member(variant, "expression")),
            ) {
                (Some(ANSI_SQL), Some(sql)) => {
                    ansi_sql.push((sql, (dialects_pointer.item(index), variant)));
                }
                (Some(dialect), _) => self.warnings.push(StructureDiagnostic {
                    code: StructureCode::OtherDialect,
                    pointer: dialects_pointer.item(index),
                    location: variant.location,
                    message: format!("the {dialect} variant is kept and not compiled"),
                }),
                (None, _) => {}
            }
        }
        ansi_sql
    }
}
