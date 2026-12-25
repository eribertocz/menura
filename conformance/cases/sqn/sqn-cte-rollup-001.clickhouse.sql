WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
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
      "menura_row"."SAL" AS "SAL"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_8_semijoin"
    GROUP BY 1
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "payroll"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "deptno" AS "deptno",
      "payroll" AS "payroll"
    FROM "menura_10_project"
  ),
  "menura_12_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_13_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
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
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_13_filter" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_aggregate" AS (
    SELECT
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_19_semijoin"
  ),
  "menura_21_project" AS (
    SELECT
      "metric_1_component_1" AS "payroll"
    FROM "menura_20_aggregate"
  ),
  "menura_22_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "deptno",
      "payroll" AS "payroll"
    FROM "menura_21_project"
  ),
  "menura_23_concatenate" AS (
    SELECT
      "deptno",
      "payroll"
    FROM "menura_11_project"
    UNION ALL
    SELECT
      "deptno",
      "payroll"
    FROM "menura_22_project"
  ),
  "menura_24_project" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "payroll" AS "PAYROLL"
    FROM "menura_23_concatenate"
  ),
  "menura_25_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "PAYROLL" AS "dimension_2"
    FROM "menura_24_project"
  ),
  "menura_26_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "payroll"
    FROM "menura_25_project"
  ),
  "menura_27_sort" AS (
    SELECT
      "deptno",
      "payroll"
    FROM "menura_26_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "payroll"
FROM "menura_27_sort"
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