WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "mgr" AS "MGR"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "MGR"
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
      "menura_row"."MGR" AS "MGR"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_aggregate" AS (
    SELECT
      "MGR" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_8_semijoin"
    GROUP BY 1
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "mgr",
      "metric_1_component_1" AS "n"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "mgr" AS "mgr",
      accurateCast({p1:Int64}, 'Nullable(Int64)') AS "g",
      "n" AS "n"
    FROM "menura_10_project"
  ),
  "menura_12_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_13_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_12_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_14_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_16_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_15_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_17_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_14_scan"
    GROUP BY 1
  ),
  "menura_18_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_filter"
    GROUP BY 1
  ),
  "menura_19_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO"
    FROM "menura_13_filter" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_aggregate" AS (
    SELECT
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_19_semijoin"
  ),
  "menura_21_project" AS (
    SELECT
      "metric_1_component_1" AS "n"
    FROM "menura_20_aggregate"
  ),
  "menura_22_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "mgr",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "g",
      "n" AS "n"
    FROM "menura_21_project"
  ),
  "menura_23_concatenate" AS (
    SELECT
      "mgr",
      "g",
      "n"
    FROM "menura_11_project"
    UNION ALL
    SELECT
      "mgr",
      "g",
      "n"
    FROM "menura_22_project"
  ),
  "menura_24_sort" AS (
    SELECT
      "mgr",
      "g",
      "n"
    FROM "menura_23_concatenate"
    ORDER BY "mgr" ASC NULLS LAST, "g" ASC NULLS LAST
  ),
  "menura_25_limit" AS (
    SELECT
      "mgr",
      "g",
      "n"
    FROM "menura_24_sort"
    ORDER BY "mgr" ASC NULLS LAST, "g" ASC NULLS LAST
    LIMIT 20
  )
SELECT
  "mgr",
  "g",
  "n"
FROM "menura_25_limit"
ORDER BY "mgr" ASC NULLS LAST, "g" ASC NULLS LAST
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