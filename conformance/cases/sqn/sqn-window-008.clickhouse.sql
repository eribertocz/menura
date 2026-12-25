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
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_3_component_1"
    FROM "menura_8_semijoin"
    GROUP BY 1
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_2_component_1" AS "metric_2_component_1",
      "metric_3_component_1" AS "metric_3_component_1",
      "metric_1_component_1" AS "metric_1",
      "metric_3_component_1" AS "metric_3"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1" AS "payroll",
      "metric_2_component_1" AS "menura.window_input_1",
      "metric_3" AS "menura.order_1"
    FROM "menura_10_project"
  ),
  "menura_12_windowfunctions" AS (
    SELECT
      "deptno",
      "payroll",
      "menura.window_input_1",
      "menura.order_1",
      CAST(max("menura.window_input_1") OVER () AS Nullable(Decimal(38, 2))) AS "MENURA.WINDOW_1"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "menura.order_1" AS "MENURA.ORDER_1",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1",
      "menura.window_input_1" AS "MENURA.WINDOW_INPUT_1",
      "payroll" AS "PAYROLL"
    FROM "menura_12_windowfunctions"
  ),
  "menura_14_project" AS (
    SELECT
      "DEPTNO" AS "DEPTNO",
      "MENURA.ORDER_1" AS "MENURA.ORDER_1",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1",
      "MENURA.WINDOW_INPUT_1" AS "MENURA.WINDOW_INPUT_1",
      "PAYROLL" AS "PAYROLL",
      CAST("MENURA.WINDOW_INPUT_1" - "MENURA.WINDOW_1" AS Nullable(Decimal(38, 2))) AS "menura.dimension_3"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "PAYROLL" AS "dimension_2",
      "menura.dimension_3" AS "dimension_3",
      "MENURA.ORDER_1" AS "dimension_4"
    FROM "menura_14_project"
  ),
  "menura_16_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "payroll",
      "dimension_3" AS "below_largest",
      "dimension_4" AS "menura.order_1"
    FROM "menura_15_project"
  ),
  "menura_17_sort" AS (
    SELECT
      "deptno",
      "payroll",
      "below_largest",
      "menura.order_1"
    FROM "menura_16_project"
    ORDER BY "menura.order_1" DESC NULLS FIRST, "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "payroll",
  "below_largest"
FROM "menura_17_sort"
ORDER BY "menura.order_1" DESC NULLS FIRST, "deptno" ASC NULLS LAST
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