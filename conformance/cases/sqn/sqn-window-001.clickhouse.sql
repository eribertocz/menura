WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL",
      "menura.row_identity"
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
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_10_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_12_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_13_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_12_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_14_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_11_scan"
    GROUP BY 1
  ),
  "menura_15_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_13_filter"
    GROUP BY 1
  ),
  "menura_16_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_10_filter" AS "menura_row"
    JOIN "menura_14_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_15_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_17_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_16_semijoin"
    GROUP BY 1
  ),
  "menura_18_project" AS (
    SELECT
      "dimension_1" AS "MENURA_KEY_1",
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_17_aggregate"
  ),
  "menura_19_project" AS (
    SELECT
      "MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_18_project"
  ),
  "menura_20_join" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL",
      "menura.row_identity",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_8_semijoin"
    LEFT JOIN "menura_19_project" ON "$1.MENURA_KEY_1" = "DEPTNO"
  ),
  "menura_21_filter" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "menura.row_identity",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_20_join"
    WHERE ("JOB" = {p1:String}) AND ("DEPTNO" = {p2:Int64} OR "DEPTNO" = {p3:Int64})
  ),
  "menura_22_deduplicate" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_21_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "$1.MENURA_SUBQUERY_VALUE", "menura.row_identity") = 1
  ),
  "menura_23_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "$1.MENURA_SUBQUERY_VALUE" AS "dimension_2",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_22_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "clerk_pay",
      "dimension_2" AS "dept_pay",
      "metric_2_component_1" AS "menura.window_input_1"
    FROM "menura_23_aggregate"
  ),
  "menura_25_windowfunctions" AS (
    SELECT
      "deptno",
      "clerk_pay",
      "dept_pay",
      "menura.window_input_1",
      CAST(sum("menura.window_input_1") OVER () AS Nullable(Decimal(38, 2))) AS "MENURA.WINDOW_1"
    FROM "menura_24_project"
  ),
  "menura_26_project" AS (
    SELECT
      "clerk_pay" AS "CLERK_PAY",
      "deptno" AS "DEPTNO",
      "dept_pay" AS "DEPT_PAY",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1"
    FROM "menura_25_windowfunctions"
  ),
  "menura_27_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "CLERK_PAY" AS "dimension_2",
      "MENURA.WINDOW_1" AS "dimension_3",
      "DEPT_PAY" AS "dimension_4"
    FROM "menura_26_project"
  ),
  "menura_28_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "clerk_pay",
      "dimension_3" AS "visible_pay",
      "dimension_4" AS "dept_pay"
    FROM "menura_27_project"
  ),
  "menura_29_sort" AS (
    SELECT
      "deptno",
      "clerk_pay",
      "visible_pay",
      "dept_pay"
    FROM "menura_28_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "clerk_pay",
  "visible_pay",
  "dept_pay"
FROM "menura_29_sort"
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