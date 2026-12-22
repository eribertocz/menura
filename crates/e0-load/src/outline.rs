//! The names and references declared by the selected semantic model, read from the data tree
//! once so that every substage that checks them works on the same located values.

use std::borrow::Cow;

use crate::cardinality::{Cardinality, cardinality};
use crate::names::{Name, is_delimited};
use crate::nodes::{items, member, text};
use crate::pointer::JsonPointer;
use crate::read::{Location, Node};

/// A string of the model document with where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocatedText<'document> {
    /// The string as written.
    pub(crate) text: &'document str,
    /// Its JSON Pointer.
    pub(crate) pointer: JsonPointer,
    /// Where it starts in the document text.
    pub(crate) location: Location,
}

/// A dataset `source` with where it is: a string as written, or the canonical text of a table
/// source object (OSS-5.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocatedSource<'document> {
    /// The text the source is read as: the string as written, or the canonical text of a table
    /// source.
    pub(crate) text: Cow<'document, str>,
    /// Its JSON Pointer.
    pub(crate) pointer: JsonPointer,
    /// Where it starts in the document text.
    pub(crate) location: Location,
}

impl LocatedSource<'_> {
    /// The source as a located string, borrowed.
    pub(crate) fn as_located(&self) -> LocatedText<'_> {
        LocatedText {
            text: &self.text,
            pointer: self.pointer.clone(),
            location: self.location,
        }
    }
}

/// A declared name or a name reference: its text and its normalized form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeclaredName<'document> {
    /// Where the name is written.
    pub(crate) written: LocatedText<'document>,
    /// The name after normalization (E0D-1.1, E0D-1.4).
    pub(crate) name: Name,
    /// Whether it is written as a delimited identifier (E0D-1.4).
    pub(crate) delimited: bool,
}

/// The selected semantic model, reduced to its names, references and expressions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelOutline<'document> {
    /// The datasets, in document order.
    pub(crate) datasets: Vec<DatasetOutline<'document>>,
    /// The relationships, in document order.
    pub(crate) relationships: Vec<RelationshipOutline<'document>>,
    /// The metrics, in document order.
    pub(crate) metrics: Vec<ElementOutline<'document>>,
}

/// One dataset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DatasetOutline<'document> {
    /// Its JSON Pointer.
    pub(crate) pointer: JsonPointer,
    /// Its name.
    pub(crate) name: Option<DeclaredName<'document>>,
    /// Its `source`.
    pub(crate) source: Option<LocatedSource<'document>>,
    /// Its fields, in document order.
    pub(crate) fields: Vec<ElementOutline<'document>>,
    /// Its dataset-scoped metrics (development format, section 4.5), in document order.
    pub(crate) metrics: Vec<ElementOutline<'document>>,
    /// Its `primary_key`, when it has one.
    pub(crate) primary_key: Option<KeyOutline<'document>>,
    /// Its `unique_keys` entries, in document order.
    pub(crate) unique_keys: Vec<KeyOutline<'document>>,
}

/// One key: `primary_key`, or one entry of `unique_keys`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyOutline<'document> {
    /// The JSON Pointer of its list of names.
    pub(crate) pointer: JsonPointer,
    /// Where its list of names starts.
    pub(crate) location: Location,
    /// Its names, in document order.
    pub(crate) names: Vec<DeclaredName<'document>>,
}

impl<'document> DatasetOutline<'document> {
    /// The names of `primary_key`, then of every `unique_keys` entry, in document order.
    pub(crate) fn key_names(&self) -> impl Iterator<Item = &DeclaredName<'document>> {
        self.primary_key
            .iter()
            .chain(&self.unique_keys)
            .flat_map(|key| &key.names)
    }

    /// The first field named `name`.
    pub(crate) fn field(&self, name: &Name) -> Option<&ElementOutline<'document>> {
        self.fields
            .iter()
            .find(|field| field.name.as_ref().is_some_and(|field| field.name == *name))
    }
}

/// One field or metric: an element with a name and an expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ElementOutline<'document> {
    /// Its JSON Pointer.
    pub(crate) pointer: JsonPointer,
    /// Its name.
    pub(crate) name: Option<DeclaredName<'document>>,
    /// The JSON Pointer of its `expression`.
    pub(crate) expression_pointer: JsonPointer,
    /// Where its `expression` starts, or the element itself when it has none.
    pub(crate) expression_location: Location,
}

/// One relationship.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RelationshipOutline<'document> {
    /// Its JSON Pointer.
    pub(crate) pointer: JsonPointer,
    /// Its name.
    pub(crate) name: Option<DeclaredName<'document>>,
    /// The dataset `from` names.
    pub(crate) from: Option<DeclaredName<'document>>,
    /// The dataset `to` names.
    pub(crate) to: Option<DeclaredName<'document>>,
    /// The names of `from_columns`.
    pub(crate) from_columns: Vec<DeclaredName<'document>>,
    /// The names of `to_columns`.
    pub(crate) to_columns: Vec<DeclaredName<'document>>,
    /// Its `cardinality` (OSS-5.3).
    pub(crate) cardinality: Cardinality,
}

/// The outline of the semantic model `model`, found at `pointer`.
pub(crate) fn outline<'document>(
    model: &'document Node,
    pointer: &JsonPointer,
) -> ModelOutline<'document> {
    let datasets_pointer = pointer.member("datasets");
    let relationships_pointer = pointer.member("relationships");
    ModelOutline {
        datasets: items(member(model, "datasets"))
            .map(|(index, node)| dataset(node, datasets_pointer.item(index)))
            .collect(),
        relationships: items(member(model, "relationships"))
            .map(|(index, node)| relationship(node, relationships_pointer.item(index)))
            .collect(),
        metrics: elements(model, pointer, "metrics"),
    }
}

/// The name of every semantic model of `document`, selected or not (E0D-2); in the development
/// line, the name of its one model.
pub(crate) fn semantic_model_names(document: &Node) -> Vec<DeclaredName<'_>> {
    let Some(models) = member(document, "semantic_model") else {
        // The development line has one model, at the top of the document (section 4.5).
        return declared(document, &JsonPointer::root(), "name")
            .into_iter()
            .collect();
    };
    let pointer = JsonPointer::root().member("semantic_model");
    items(Some(models))
        .filter_map(|(index, model)| declared(model, &pointer.item(index), "name"))
        .collect()
}

fn dataset(node: &Node, pointer: JsonPointer) -> DatasetOutline<'_> {
    let unique_keys_pointer = pointer.member("unique_keys");
    DatasetOutline {
        name: declared(node, &pointer, "name"),
        source: located_source(node, &pointer),
        fields: elements(node, &pointer, "fields"),
        metrics: elements(node, &pointer, "metrics"),
        primary_key: member(node, "primary_key")
            .map(|list| key(list, pointer.member("primary_key"))),
        unique_keys: items(member(node, "unique_keys"))
            .map(|(index, list)| key(list, unique_keys_pointer.item(index)))
            .collect(),
        pointer,
    }
}

fn key(list: &Node, pointer: JsonPointer) -> KeyOutline<'_> {
    KeyOutline {
        names: name_list(Some(list), &pointer),
        location: list.location,
        pointer,
    }
}

/// The items of the list member `key` of `node`, as elements.
fn elements<'document>(
    node: &'document Node,
    pointer: &JsonPointer,
    key: &str,
) -> Vec<ElementOutline<'document>> {
    let list_pointer = pointer.member(key);
    items(member(node, key))
        .map(|(index, item)| element(item, list_pointer.item(index)))
        .collect()
}

fn element(node: &Node, pointer: JsonPointer) -> ElementOutline<'_> {
    ElementOutline {
        name: declared(node, &pointer, "name"),
        expression_pointer: pointer.member("expression"),
        expression_location: member(node, "expression")
            .map_or(node.location, |value| value.location),
        pointer,
    }
}

fn relationship(node: &Node, pointer: JsonPointer) -> RelationshipOutline<'_> {
    RelationshipOutline {
        name: declared(node, &pointer, "name"),
        from: declared(node, &pointer, "from"),
        to: declared(node, &pointer, "to"),
        from_columns: names(node, &pointer, "from_columns"),
        to_columns: names(node, &pointer, "to_columns"),
        cardinality: cardinality(node),
        pointer,
    }
}

/// The string member `key` of `node`, located.
fn located<'document>(
    node: &'document Node,
    pointer: &JsonPointer,
    key: &str,
) -> Option<LocatedText<'document>> {
    let value = member(node, key)?;
    Some(LocatedText {
        text: text(Some(value))?,
        pointer: pointer.member(key),
        location: value.location,
    })
}

/// The `source` of the dataset `node`, located at `pointer`.
fn located_source<'document>(
    node: &'document Node,
    pointer: &JsonPointer,
) -> Option<LocatedSource<'document>> {
    let value = member(node, "source")?;
    Some(LocatedSource {
        text: source_text(value)?,
        pointer: pointer.member("source"),
        location: value.location,
    })
}

/// The text a dataset `source` value is read as (OSS-5.6): a string as written; for a table
/// source object, `{kind: table, identifier: […]}`, its canonical text, each part an SQL
/// delimited identifier with every `"` inside it doubled, the parts joined by `.`. `None` for
/// any other value, which E0.b rejects.
pub(crate) fn source_text(value: &Node) -> Option<Cow<'_, str>> {
    if let Some(written) = text(Some(value)) {
        return Some(Cow::Borrowed(written));
    }
    if text(member(value, "kind")) != Some("table") {
        return None;
    }
    let parts: Option<Vec<String>> = items(member(value, "identifier"))
        .map(|(_, part)| text(Some(part)).map(|part| format!("\"{}\"", part.replace('"', "\"\""))))
        .collect();
    Some(Cow::Owned(parts?.join(".")))
}

/// The string member `key` of `node`, as a declared name.
fn declared<'document>(
    node: &'document Node,
    pointer: &JsonPointer,
    key: &str,
) -> Option<DeclaredName<'document>> {
    located(node, pointer, key).map(into_name)
}

/// The strings of the list member `key` of `node`, as declared names.
fn names<'document>(
    node: &'document Node,
    pointer: &JsonPointer,
    key: &str,
) -> Vec<DeclaredName<'document>> {
    name_list(member(node, key), &pointer.member(key))
}

fn name_list<'document>(
    list: Option<&'document Node>,
    pointer: &JsonPointer,
) -> Vec<DeclaredName<'document>> {
    items(list)
        .filter_map(|(index, item)| {
            Some(into_name(LocatedText {
                text: text(Some(item))?,
                pointer: pointer.item(index),
                location: item.location,
            }))
        })
        .collect()
}

fn into_name(written: LocatedText<'_>) -> DeclaredName<'_> {
    DeclaredName {
        name: Name::declared(written.text),
        delimited: is_delimited(written.text),
        written,
    }
}
