WITH
  "menura_1_scan" AS (
    SELECT
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."salgrade"
  ),
  "menura_2_scan" AS (
    SELECT
      "deptno" AS "E.DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_3_filter" AS (
    SELECT
      "E.DEPTNO"
    FROM "menura_2_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_4_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_5_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_6_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_5_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_7_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_4_scan"
    GROUP BY 1
  ),
  "menura_8_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_6_filter"
    GROUP BY 1
  ),
  "menura_9_semijoin" AS (
    SELECT
      "menura_row"."E.DEPTNO" AS "E.DEPTNO"
    FROM "menura_3_filter" AS "menura_row"
    JOIN "menura_7_related" AS "menura_related" ON "menura_row"."E.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_8_visible" AS "menura_visible" ON "menura_row"."E.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_10_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO",
      "dname" AS "D.DNAME"
    FROM "hr"."dept"
  ),
  "menura_11_filter" AS (
    SELECT
      "D.DEPTNO",
      "D.DNAME"
    FROM "menura_10_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_12_join" AS (
    SELECT
      "D.DNAME"
    FROM "menura_9_semijoin"
    RIGHT JOIN "menura_11_filter" ON "E.DEPTNO" = "D.DEPTNO"
  ),
  "menura_13_join" AS (
    SELECT
      "menura.row_identity",
      "D.DNAME"
    FROM "menura_1_scan"
    CROSS JOIN "menura_12_join"
  ),
  "menura_14_deduplicate" AS (
    SELECT
      "D.DNAME"
    FROM "menura_13_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "D.DNAME", "menura.row_identity") = 1
  ),
  "menura_15_aggregate" AS (
    SELECT
      "D.DNAME" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_14_deduplicate"
    GROUP BY 1
  ),
  "menura_16_project" AS (
    SELECT
      "dimension_1" AS "dname",
      "metric_1_component_1" AS "grades"
    FROM "menura_15_aggregate"
  ),
  "menura_17_sort" AS (
    SELECT
      "dname",
      "grades"
    FROM "menura_16_project"
    ORDER BY "dname" ASC NULLS LAST
  )
SELECT
  "dname",
  "grades"
FROM "menura_17_sort"
ORDER BY "dname" ASC NULLS LAST
SETTINGS
  join_use_nulls = 1,
  transform_null_in = 0,
  prefer_column_name_to_alias = 1,
  enable_positional_arguments = 1,
  short_circuit_function_evaluation = 'force_enable',
  enable_extended_results_for_datetime_functions = 1,
  aggregate_functions_null_for_empty = 1,
  decimal_check_overflow = 1,
  use_variant_as_common_type = 0