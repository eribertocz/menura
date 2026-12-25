WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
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
      "menura_row"."JOB" AS "JOB"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_project" AS (
    SELECT
      "JOB" AS "dimension_1"
    FROM "menura_8_semijoin"
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1"
    FROM "menura_9_project"
  ),
  "menura_11_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1"
    FROM "menura_10_project"
  ),
  "menura_12_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_11_project"
    GROUP BY 1
  ),
  "menura_13_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_12_aggregate"
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.raw_1" AS "MENURA.RAW_1"
    FROM "menura_14_project"
  ),
  "menura_16_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_17_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
    FROM "menura_16_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_18_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_19_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_20_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_19_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_21_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_18_scan"
    GROUP BY 1
  ),
  "menura_22_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_20_filter"
    GROUP BY 1
  ),
  "menura_23_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_17_filter" AS "menura_row"
    JOIN "menura_21_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_22_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_24_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_23_semijoin"
    GROUP BY 1
  ),
  "menura_25_project" AS (
    SELECT
      "dimension_1" AS "MENURA_KEY_1",
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_24_aggregate"
  ),
  "menura_26_project" AS (
    SELECT
      "MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_25_project"
  ),
  "menura_27_join" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.RAW_1",
      "$1.MENURA_KEY_1",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_15_project"
    LEFT JOIN "menura_26_project" ON "$1.MENURA_KEY_1" = "MENURA.KEY_1"
  ),
  "menura_28_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "MENURA.RAW_1" AS "dimension_2",
      "$1.MENURA_SUBQUERY_VALUE" AS "dimension_3"
    FROM "menura_27_join"
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "job",
      "dimension_2" AS "staff",
      "dimension_3" AS "payroll"
    FROM "menura_28_project"
  ),
  "menura_30_sort" AS (
    SELECT
      "job",
      "staff",
      "payroll"
    FROM "menura_29_project"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job",
  "staff",
  "payroll"
FROM "menura_30_sort"
ORDER BY "job" ASC NULLS LAST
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