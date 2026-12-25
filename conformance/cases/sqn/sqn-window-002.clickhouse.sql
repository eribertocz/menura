WITH
  "menura_1_scan" AS (
    SELECT
      "comm" AS "COMM",
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "COMM",
      "DEPTNO",
      "EMPNO",
      "ENAME"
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
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."ENAME" AS "ENAME"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_filter" AS (
    SELECT
      "COMM",
      "DEPTNO",
      "EMPNO",
      "ENAME"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" = {p1:Int64} OR "DEPTNO" = {p2:Int64}
  ),
  "menura_10_project" AS (
    SELECT
      "ENAME" AS "dimension_1",
      "COMM" AS "dimension_2",
      "EMPNO" AS "dimension_3",
      "COMM" AS "dimension_4"
    FROM "menura_9_filter"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "ename",
      "dimension_2" AS "comm",
      "dimension_3" AS "menura.order_1",
      "dimension_4" AS "menura.window_input_1"
    FROM "menura_10_project"
  ),
  "menura_12_windowfunctions" AS (
    SELECT
      "ename",
      "comm",
      "menura.order_1",
      "menura.window_input_1",
      accurateCast(rank() OVER (ORDER BY "menura.window_input_1" DESC NULLS FIRST), 'Nullable(Int64)') AS "MENURA.WINDOW_1",
      accurateCast(dense_rank() OVER (ORDER BY "menura.window_input_1" ASC NULLS LAST), 'Nullable(Int64)') AS "MENURA.WINDOW_2",
      accurateCast(rank() OVER (ORDER BY "menura.window_input_1" DESC NULLS LAST), 'Nullable(Int64)') AS "MENURA.WINDOW_3"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "comm" AS "COMM",
      "ename" AS "ENAME",
      "menura.order_1" AS "MENURA.ORDER_1",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1",
      "MENURA.WINDOW_2" AS "MENURA.WINDOW_2",
      "MENURA.WINDOW_3" AS "MENURA.WINDOW_3"
    FROM "menura_12_windowfunctions"
  ),
  "menura_14_project" AS (
    SELECT
      "ENAME" AS "dimension_1",
      "COMM" AS "dimension_2",
      "MENURA.WINDOW_1" AS "dimension_3",
      "MENURA.WINDOW_2" AS "dimension_4",
      "MENURA.WINDOW_3" AS "dimension_5",
      "MENURA.ORDER_1" AS "dimension_6"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "ename",
      "dimension_2" AS "comm",
      "dimension_3" AS "commission_rank",
      "dimension_4" AS "dense_rank_up",
      "dimension_5" AS "rank_nulls_last",
      "dimension_6" AS "menura.order_1"
    FROM "menura_14_project"
  ),
  "menura_16_sort" AS (
    SELECT
      "ename",
      "comm",
      "commission_rank",
      "dense_rank_up",
      "rank_nulls_last",
      "menura.order_1"
    FROM "menura_15_project"
    ORDER BY "commission_rank" ASC NULLS LAST, "menura.order_1" ASC NULLS LAST
  )
SELECT
  "ename",
  "comm",
  "commission_rank",
  "dense_rank_up",
  "rank_nulls_last"
FROM "menura_16_sort"
ORDER BY "commission_rank" ASC NULLS LAST, "menura.order_1" ASC NULLS LAST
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