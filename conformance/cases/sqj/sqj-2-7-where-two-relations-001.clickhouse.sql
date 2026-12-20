WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_4_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_5_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO",
      "loc" AS "D.LOC"
    FROM "hr"."dept"
  ),
  "menura_10_filter" AS (
    SELECT
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_join" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity",
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_8_semijoin"
    INNER JOIN "menura_10_filter" ON "DEPTNO" = "D.DEPTNO"
  ),
  "menura_12_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity",
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_11_join"
    WHERE ("JOB" = {p1:String}) OR ("D.LOC" = {p2:String})
  ),
  "menura_13_deduplicate" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity",
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_12_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "D.LOC", "menura.row_identity") = 1
  ),
  "menura_14_aggregate" AS (
    SELECT
      "D.LOC" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_13_deduplicate"
    GROUP BY 1
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "loc",
      "metric_1_component_1" AS "n"
    FROM "menura_14_aggregate"
  ),
  "menura_16_sort" AS (
    SELECT
      "loc",
      "n"
    FROM "menura_15_project"
    ORDER BY "loc" ASC NULLS LAST
  )
SELECT
  "loc",
  "n"
FROM "menura_16_sort"
ORDER BY "loc" ASC NULLS LAST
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