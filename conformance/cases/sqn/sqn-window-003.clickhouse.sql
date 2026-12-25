WITH
  "menura_1_scan" AS (
    SELECT
      "comm" AS "COMM",
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "COMM",
      "DEPTNO",
      "EMPNO",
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
      "menura_row"."COMM" AS "COMM",
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."SAL" AS "SAL"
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
      "SAL"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" = {p1:Int64} OR "DEPTNO" = {p2:Int64}
  ),
  "menura_10_project" AS (
    SELECT
      "EMPNO" AS "dimension_1",
      "COMM" AS "dimension_2",
      "COMM" AS "dimension_3",
      "EMPNO" AS "dimension_4",
      "SAL" AS "dimension_5",
      "DEPTNO" AS "dimension_6"
    FROM "menura_9_filter"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "empno",
      "dimension_2" AS "comm",
      "dimension_3" AS "menura.window_input_1",
      "dimension_4" AS "menura.window_input_2",
      "dimension_5" AS "menura.window_input_3",
      "dimension_6" AS "menura.window_input_4"
    FROM "menura_10_project"
  ),
  "menura_12_windowfunctions" AS (
    SELECT
      "empno",
      "comm",
      "menura.window_input_1",
      "menura.window_input_2",
      "menura.window_input_3",
      "menura.window_input_4",
      CAST(lagInFrame(CAST("menura.window_input_1" AS Nullable(Decimal(7, 2))), {p3:Int64}, CAST(-{p4:Decimal(3, 2)} AS Nullable(Decimal(7, 2)))) OVER (ORDER BY "menura.window_input_2" ASC NULLS LAST ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) AS Nullable(Decimal(7, 2))) AS "MENURA.WINDOW_1",
      CAST(leadInFrame(CAST("menura.window_input_1" AS Nullable(Decimal(7, 2))), {p5:Int64}) OVER (ORDER BY "menura.window_input_2" ASC NULLS LAST ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) AS Nullable(Decimal(7, 2))) AS "MENURA.WINDOW_2",
      CAST(lagInFrame(CAST("menura.window_input_3" AS Nullable(Decimal(7, 2))), {p6:Int64}) OVER (PARTITION BY "menura.window_input_4" ORDER BY "menura.window_input_2" ASC NULLS LAST ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) AS Nullable(Decimal(7, 2))) AS "MENURA.WINDOW_3"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "comm" AS "COMM",
      "empno" AS "EMPNO",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1",
      "MENURA.WINDOW_2" AS "MENURA.WINDOW_2",
      "MENURA.WINDOW_3" AS "MENURA.WINDOW_3"
    FROM "menura_12_windowfunctions"
  ),
  "menura_14_project" AS (
    SELECT
      "EMPNO" AS "dimension_1",
      "COMM" AS "dimension_2",
      "MENURA.WINDOW_1" AS "dimension_3",
      "MENURA.WINDOW_2" AS "dimension_4",
      "MENURA.WINDOW_3" AS "dimension_5"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "empno",
      "dimension_2" AS "comm",
      "dimension_3" AS "lag_comm",
      "dimension_4" AS "lead_comm",
      "dimension_5" AS "previous_sal"
    FROM "menura_14_project"
  ),
  "menura_16_sort" AS (
    SELECT
      "empno",
      "comm",
      "lag_comm",
      "lead_comm",
      "previous_sal"
    FROM "menura_15_project"
    ORDER BY "empno" ASC NULLS LAST
  )
SELECT
  "empno",
  "comm",
  "lag_comm",
  "lead_comm",
  "previous_sal"
FROM "menura_16_sort"
ORDER BY "empno" ASC NULLS LAST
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