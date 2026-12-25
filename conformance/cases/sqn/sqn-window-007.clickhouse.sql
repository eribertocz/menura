WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME",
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
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."ENAME" AS "ENAME",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_project" AS (
    SELECT
      "ENAME" AS "dimension_1",
      "SAL" AS "dimension_2",
      "EMPNO" AS "dimension_3",
      "DEPTNO" AS "dimension_4"
    FROM "menura_8_semijoin"
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "ename",
      "dimension_2" AS "menura.window_input_1",
      "dimension_3" AS "menura.order_1",
      "dimension_4" AS "menura.window_input_2"
    FROM "menura_9_project"
  ),
  "menura_11_windowfunctions" AS (
    SELECT
      "ename",
      "menura.window_input_1",
      "menura.order_1",
      "menura.window_input_2",
      CAST(min("menura.window_input_1") OVER (PARTITION BY "menura.window_input_2") AS Nullable(Decimal(7, 2))) AS "MENURA.WINDOW_1"
    FROM "menura_10_project"
  ),
  "menura_12_project" AS (
    SELECT
      "ename" AS "ENAME",
      "menura.order_1" AS "MENURA.ORDER_1",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1",
      "menura.window_input_1" AS "MENURA.WINDOW_INPUT_1"
    FROM "menura_11_windowfunctions"
  ),
  "menura_13_project" AS (
    SELECT
      "ENAME" AS "ENAME",
      "MENURA.ORDER_1" AS "MENURA.ORDER_1",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1",
      "MENURA.WINDOW_INPUT_1" AS "MENURA.WINDOW_INPUT_1",
      CAST("MENURA.WINDOW_INPUT_1" - "MENURA.WINDOW_1" AS Nullable(Decimal(8, 2))) AS "menura.dimension_2"
    FROM "menura_12_project"
  ),
  "menura_14_project" AS (
    SELECT
      "ENAME" AS "dimension_1",
      "menura.dimension_2" AS "dimension_2",
      "MENURA.ORDER_1" AS "dimension_3"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "ename",
      "dimension_2" AS "above_lowest",
      "dimension_3" AS "menura.order_1"
    FROM "menura_14_project"
  ),
  "menura_16_sort" AS (
    SELECT
      "ename",
      "above_lowest",
      "menura.order_1"
    FROM "menura_15_project"
    ORDER BY "menura.order_1" ASC NULLS LAST
  )
SELECT
  "ename",
  "above_lowest"
FROM "menura_16_sort"
ORDER BY "menura.order_1" ASC NULLS LAST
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