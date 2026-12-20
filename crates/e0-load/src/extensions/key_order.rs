//! The written order of the member names of every object inside `data`.
//!
//! `data` is read into JSON values whose objects order their members by name, but diagnostics of
//! one code inside one `data` member follow their order in the text (E0-4.3, BIZ-6.1.2,
//! SID-6.1.2). The order is recorded here, for the text of a release-format entry and for the
//! YAML object of a development-line entry alike (E0C-2.8).

use serde_json::{Map, Value as Json};

use crate::pointer::key_text;
use crate::read::{Node, Value};

/// The written order of the members of one JSON value: for an object, its member names in text
/// order, each with the order inside its value; for a list, the order inside each item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KeyOrder {
    /// The members of an object, in text order; empty for any other value.
    members: Vec<(String, KeyOrder)>,
    /// The items of a list, in order; empty for any other value.
    items: Vec<KeyOrder>,
}

/// The order of a value that has no member and no item.
static NONE: KeyOrder = KeyOrder {
    members: Vec::new(),
    items: Vec::new(),
};

impl KeyOrder {
    /// The order of an object whose members, in text order, have the orders `members`.
    pub(crate) fn object(members: Vec<(String, KeyOrder)>) -> Self {
        Self {
            members,
            items: Vec::new(),
        }
    }

    /// The order of a list whose items have the orders `items`.
    pub(crate) fn list(items: Vec<KeyOrder>) -> Self {
        Self {
            members: Vec::new(),
            items,
        }
    }

    /// The order inside the value of the member `name`; the first one when it is repeated.
    #[must_use]
    pub(crate) fn member(&self, name: &str) -> &KeyOrder {
        self.members
            .iter()
            .find(|(member, _)| member == name)
            .map_or(&NONE, |(_, order)| order)
    }

    /// The members of `object`, the value this order was recorded for, in text order. A
    /// member the order does not know follows, by name.
    #[must_use]
    pub(crate) fn ordered<'json>(
        &self,
        object: &'json Map<String, Json>,
    ) -> Vec<(&'json str, &'json Json)> {
        let mut ordered: Vec<(&str, &Json)> = Vec::with_capacity(object.len());
        for (name, _) in &self.members {
            if let Some((key, value)) = object.get_key_value(name)
                && !ordered.iter().any(|(seen, _)| *seen == key.as_str())
            {
                ordered.push((key.as_str(), value));
            }
        }
        for (key, value) in object {
            if !self.members.iter().any(|(name, _)| name == key) {
                ordered.push((key.as_str(), value));
            }
        }
        ordered
    }
}

/// The written order of the YAML value `node` (MDL-2.4); a key that is not a string is named
/// by its text, as the JSON form of the value reports it (E0C-2.8).
pub(crate) fn node_order(node: &Node) -> KeyOrder {
    match &node.value {
        Value::Sequence(items) => KeyOrder::list(items.iter().map(node_order).collect()),
        Value::Mapping(entries) => KeyOrder::object(
            entries
                .iter()
                .map(|entry| (key_text(&entry.key), node_order(&entry.value)))
                .collect(),
        ),
        _ => KeyOrder::default(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::node_order;
    use crate::extensions::members::read_members;
    use crate::read::read_document;

    fn names(order: &super::KeyOrder, value: &serde_json::Value) -> Vec<String> {
        let object = value.as_object().expect("an object");
        order
            .ordered(object)
            .into_iter()
            .map(|(name, _)| name.to_owned())
            .collect()
    }

    #[test]
    fn e0_4_3_the_text_order_of_members_is_kept_at_any_depth() {
        let text = r#"{"z": 1, "a": {"y": [{"q": 1}], "c": 3}}"#;
        let members = read_members(text).expect("valid JSON");
        assert_eq!(names(&members.order, &members.value), ["z", "a"]);
        let inner = &members.value["a"];
        assert_eq!(names(members.order.member("a"), inner), ["y", "c"]);
    }

    #[test]
    fn e0c_2_8_a_yaml_object_keeps_its_text_order() {
        let document = read_document(b"{z: 1, a: {y: 2, c: 3}}\n").expect("the document is read");
        let order = node_order(&document);
        let value = json!({"z": 1, "a": {"y": 2, "c": 3}});
        assert_eq!(names(&order, &value), ["z", "a"]);
        assert_eq!(names(order.member("a"), &value["a"]), ["y", "c"]);
    }
}
