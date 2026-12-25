WITH
  "menura_1_scan" AS (
    SELECT
      "comm" AS "COMM",
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "COMM",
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
      "menura_row"."COMM" AS "COMM",
      "menura_row"."DEPTNO" AS "DEPTNO"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_project" AS (
    SELECT
      "COMM" AS "dimension_1",
      "COMM" AS "dimension_2",
      "COMM" AS "dimension_3",
      "COMM" AS "dimension_4"
    FROM "menura_8_semijoin"
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "menura.value_1_1",
      "dimension_2" AS "menura.value_2_1",
      "dimension_3" AS "menura.value_3_1",
      "dimension_4" AS "menura.value_4_1"
    FROM "menura_9_project"
  ),
  "menura_11_project" AS (
    SELECT
      "menura.value_1_1" AS "MENURA.VALUE_1_1",
      "menura.value_2_1" AS "MENURA.VALUE_2_1",
      "menura.value_3_1" AS "MENURA.VALUE_3_1",
      "menura.value_4_1" AS "MENURA.VALUE_4_1"
    FROM "menura_10_project"
  ),
  "menura_12_aggregate" AS (
    SELECT
      CAST(CASE WHEN coalesce(count(toFloat64("MENURA.VALUE_1_1")), 0) < 1 THEN NULL ELSE quantileExactInclusive(0.5)(toFloat64("MENURA.VALUE_1_1")) END AS Nullable(Float64)) AS "metric_1_component_1",
      CAST(CASE WHEN coalesce(count(toFloat64("MENURA.VALUE_2_1")), 0) < 1 THEN NULL ELSE quantileExactInclusive(0.5)(toFloat64("MENURA.VALUE_2_1")) END AS Nullable(Float64)) AS "metric_2_component_1",
      CAST(CASE WHEN coalesce(count(toFloat64("MENURA.VALUE_3_1")), 0) < 1 THEN NULL ELSE quantileExactInclusive(0.25)(toFloat64("MENURA.VALUE_3_1")) END AS Nullable(Float64)) AS "metric_3_component_1",
      CAST(CASE WHEN coalesce(count(toFloat64("MENURA.VALUE_4_1")), 0) < 1 THEN NULL ELSE arraySort(groupArray(toFloat64("MENURA.VALUE_4_1")))[greatest(intDiv(count(toFloat64("MENURA.VALUE_4_1")) * 25 + 99, 100), 1)] END AS Nullable(Float64)) AS "metric_4_component_1"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_2_component_1" AS "metric_2_component_1",
      "metric_3_component_1" AS "metric_3_component_1",
      "metric_4_component_1" AS "metric_4_component_1"
    FROM "menura_12_aggregate"
  ),
  "menura_14_project" AS (
    SELECT
      "metric_1_component_1" AS "median_comm",
      "metric_2_component_1" AS "cont_p50",
      "metric_3_component_1" AS "cont_p25",
      "metric_4_component_1" AS "disc_p25"
    FROM "menura_13_project"
  )
SELECT
  "median_comm",
  "cont_p50",
  "cont_p25",
  "disc_p25"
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