//! The words the structure reader looks for around a nested query.

/// Aggregate function names whose argument cannot be a scalar subquery (SQN-2.5).
pub(super) const AGGREGATES: [&str; 22] = [
    "AGG",
    "MEASURE",
    "SUM",
    "COUNT",
    "AVG",
    "MIN",
    "MAX",
    "MEDIAN",
    "MODE",
    "STDDEV",
    "STDDEV_POP",
    "STDDEV_SAMP",
    "VARIANCE",
    "VAR_POP",
    "VAR_SAMP",
    "PERCENTILE_CONT",
    "PERCENTILE_DISC",
    "ANY_VALUE",
    "COUNT_DISTINCT",
    "STRING_AGG",
    "LISTAGG",
    "ARRAY_AGG",
];

/// Words that end a relation, and so are never the alias of a derived table.
pub(super) const RELATION_ENDS: [&str; 18] = [
    "JOIN",
    "INNER",
    "LEFT",
    "RIGHT",
    "FULL",
    "CROSS",
    "OUTER",
    "NATURAL",
    "ON",
    "USING",
    "WHERE",
    "GROUP",
    "HAVING",
    "ORDER",
    "LIMIT",
    "UNION",
    "INTERSECT",
    "EXCEPT",
];
