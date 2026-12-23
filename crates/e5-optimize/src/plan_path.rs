//! The path of a node in the input plan, extended by one step per input in constant time.
//!
//! A rewrite that copied the path of a node into each of its inputs would take time quadratic
//! in the depth of the plan, such as a long chain of `SemiJoin` nodes (R9); a path shares its
//! parent instead, and its steps are listed only for a record.

use std::rc::Rc;

/// The path of a node: the input positions that lead to it from the root, which is the
/// empty path.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlanPath(Option<Rc<(PlanPath, usize)>>);

impl PlanPath {
    /// The path of the input at `position` of the node at this path.
    pub(crate) fn child(&self, position: usize) -> Self {
        Self(Some(Rc::new((self.clone(), position))))
    }

    /// The input positions of the path, from the root.
    pub(crate) fn steps(&self) -> Vec<usize> {
        let mut steps = Vec::new();
        let mut current = self;
        while let Some(link) = &current.0 {
            steps.push(link.1);
            current = &link.0;
        }
        steps.reverse();
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::PlanPath;

    #[test]
    fn a_path_lists_its_steps_from_the_root() {
        let root = PlanPath::default();
        assert!(root.steps().is_empty());
        assert_eq!(root.child(1).child(0).child(2).steps(), vec![1, 0, 2]);
    }
}
