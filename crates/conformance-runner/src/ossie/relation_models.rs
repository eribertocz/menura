//! The models that the relations of a Layer 2 query name (CS-4.4, "Relations"): the first part
//! of each qualified name `<model name>.<dataset name>` written where a query reads a relation.

use std::collections::BTreeSet;

#[cfg(test)]
mod tests {
    use super::*;

    fn models(sql: &str) -> Vec<String> {
        relation_models(sql).into_iter().collect()
    }

    #[test]
    fn cs_4_4_the_relations_of_a_query_name_their_model_by_their_first_part() {
        assert_eq!(
            models("SELECT AGG(sum_sal) FROM scott_model.emp WHERE deptno = 30"),
            ["scott_model"]
        );
        assert_eq!(
            models(
                "SELECT a.k FROM natural_model.a a\n  NATURAL JOIN natural_model.b b\n  JOIN scott_model.dept d ON a.k = d.deptno"
            ),
            ["natural_model", "scott_model"]
        );
        assert_eq!(
            models("SELECT 1 FROM m.a AS x, n.b y, (SELECT 1 FROM o.c) z"),
            ["m", "n", "o"]
        );
        assert_eq!(
            models(
                "WITH t AS (SELECT sum_sal FROM scott_model.emp)\nSELECT b.sal FROM t NATURAL JOIN (SELECT 2 AS sal) b"
            ),
            ["scott_model"]
        );
    }

    #[test]
    fn cs_4_4_a_qualified_column_after_from_inside_an_expression_is_no_relation() {
        assert_eq!(
            models(
                "SELECT EXTRACT(YEAR FROM e.hiredate), TRIM(BOTH FROM e.ename) FROM m.emp e WHERE e.job IS NOT DISTINCT FROM g.job"
            ),
            ["m"]
        );
        assert_eq!(
            models("SELECT 'FROM x.y' -- FROM c.d\n/* JOIN p.q */ FROM m.emp"),
            ["m"]
        );
        assert!(models("SELECT 1").is_empty());
        assert!(models("SELECT ename FROM emp").is_empty());
    }
}
