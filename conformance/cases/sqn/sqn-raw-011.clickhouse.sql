WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO"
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
      "menura_row"."DEPTNO" AS "DEPTNO"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_project" AS (
    SELECT
      "DEPTNO" AS "DEPTNO",
      CAST({p1:Bool} AS Nullable(Bool)) AS "menura.dimension_1"
    FROM "menura_8_semijoin"
  ),
  "menura_10_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_9_project"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "menura.row"
    FROM "menura_10_project"
  ),
  "menura_12_aggregate" AS (
    SELECT
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_12_aggregate"
  ),
  "menura_14_project" AS (
    SELECT
      "metric_1_component_1" AS "staff"
    FROM "menura_13_project"
  )
SELECT
  "staff"
FROM "menura_14_project"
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