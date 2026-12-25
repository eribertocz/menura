WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_3_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_5_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_6_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_7_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_6_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_8_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_scan"
    GROUP BY 1
  ),
  "menura_9_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_7_filter"
    GROUP BY 1
  ),
  "menura_10_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_10_semijoin"
    GROUP BY 1
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "MENURA_KEY_1",
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_11_aggregate"
  ),
  "menura_13_project" AS (
    SELECT
      "MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_12_project"
  ),
  "menura_14_join" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "$1.MENURA_KEY_1",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_2_filter"
    LEFT JOIN "menura_13_project" ON "$1.MENURA_KEY_1" = "DEPTNO"
  ),
  "menura_15_project" AS (
    SELECT
      "DEPTNO" AS "DEPTNO",
      "menura.row_identity" AS "menura.row_identity",
      "$1.MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      accurateCast(accurateCast(coalesce(accurateCast("$1.MENURA_SUBQUERY_VALUE", 'Nullable(Int64)'), accurateCast({p1:Int64}, 'Nullable(Int64)')), 'Nullable(Int64)'), 'Nullable(Int64)') AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_14_join"
  ),
  "menura_16_deduplicate" AS (
    SELECT
      "DEPTNO",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_15_project"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "$1.MENURA_SUBQUERY_VALUE", "menura.row_identity") = 1
  ),
  "menura_17_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "$1.MENURA_SUBQUERY_VALUE" AS "dimension_2",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_16_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_18_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "employees",
      "metric_1_component_1" AS "departments"
    FROM "menura_17_aggregate"
  ),
  "menura_19_sort" AS (
    SELECT
      "deptno",
      "employees",
      "departments"
    FROM "menura_18_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "employees",
  "departments"
FROM "menura_19_sort"
ORDER BY "deptno" ASC NULLS LAST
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