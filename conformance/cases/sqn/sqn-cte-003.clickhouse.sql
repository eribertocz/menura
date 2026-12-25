WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "dname" AS "DNAME",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_3_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_5_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_6_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_7_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_6_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_8_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_scan"
    GROUP BY 1
  ),
  "menura_9_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_7_filter"
    GROUP BY 1
  ),
  "menura_10_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_10_semijoin"
    GROUP BY 1
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "payroll"
    FROM "menura_11_aggregate"
  ),
  "menura_13_project" AS (
    SELECT
      "deptno" AS "A.DEPTNO",
      "payroll" AS "A.PAYROLL"
    FROM "menura_12_project"
  ),
  "menura_14_join" AS (
    SELECT
      "DNAME",
      "menura.row_identity",
      "A.DEPTNO",
      "A.PAYROLL"
    FROM "menura_2_filter"
    INNER JOIN "menura_13_project" ON "DEPTNO" = "A.DEPTNO"
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_16_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_15_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_17_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_18_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_19_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_18_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_20_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_17_scan"
    GROUP BY 1
  ),
  "menura_21_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_19_filter"
    GROUP BY 1
  ),
  "menura_22_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_16_filter" AS "menura_row"
    JOIN "menura_20_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_21_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_23_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_22_semijoin"
    GROUP BY 1
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "payroll"
    FROM "menura_23_aggregate"
  ),
  "menura_25_project" AS (
    SELECT
      "deptno" AS "B.DEPTNO",
      "payroll" AS "B.PAYROLL"
    FROM "menura_24_project"
  ),
  "menura_26_join" AS (
    SELECT
      "DNAME",
      "menura.row_identity",
      "A.PAYROLL",
      "B.PAYROLL"
    FROM "menura_14_join"
    INNER JOIN "menura_25_project" ON "A.DEPTNO" = "B.DEPTNO"
  ),
  "menura_27_filter" AS (
    SELECT
      "DNAME",
      "menura.row_identity",
      "A.PAYROLL"
    FROM "menura_26_join"
    WHERE "B.PAYROLL" > {p1:Int64}
  ),
  "menura_28_deduplicate" AS (
    SELECT
      "DNAME",
      "A.PAYROLL"
    FROM "menura_27_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DNAME", "A.PAYROLL", "menura.row_identity") = 1
  ),
  "menura_29_aggregate" AS (
    SELECT
      "DNAME" AS "dimension_1",
      "A.PAYROLL" AS "dimension_2",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_28_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_30_project" AS (
    SELECT
      "dimension_1" AS "dname",
      "dimension_2" AS "payroll",
      "metric_1_component_1" AS "departments"
    FROM "menura_29_aggregate"
  ),
  "menura_31_sort" AS (
    SELECT
      "dname",
      "payroll",
      "departments"
    FROM "menura_30_project"
    ORDER BY "dname" ASC NULLS LAST
  )
SELECT
  "dname",
  "payroll",
  "departments"
FROM "menura_31_sort"
ORDER BY "dname" ASC NULLS LAST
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