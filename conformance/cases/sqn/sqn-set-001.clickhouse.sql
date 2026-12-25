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
      "metric_1_component_1" AS "dept_sal"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "dept_sal" AS "DEPT_SAL"
    FROM "menura_10_project"
  ),
  "menura_12_project" AS (
    SELECT
      "DEPT_SAL" AS "DEPT_SAL",
      CAST(CAST("DEPT_SAL" AS Nullable(Float64)) AS Nullable(Float64)) AS "menura.dimension_1"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_12_project"
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "menura.value_1_1"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "menura.value_1_1" AS "MENURA.VALUE_1_1"
    FROM "menura_14_project"
  ),
  "menura_16_aggregate" AS (
    SELECT
      CAST(CASE WHEN coalesce(count("MENURA.VALUE_1_1"), 0) = 0 THEN NULL ELSE toFloat64(sum("MENURA.VALUE_1_1")) / toFloat64(count("MENURA.VALUE_1_1")) END AS Nullable(Float64)) AS "metric_1_component_1"
    FROM "menura_15_project"
  ),
  "menura_17_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_16_aggregate"
  ),
  "menura_18_project" AS (
    SELECT
      "metric_1_component_1" AS "amount"
    FROM "menura_17_project"
  ),
  "menura_19_project" AS (
    SELECT
      "amount" AS "amount"
    FROM "menura_18_project"
  ),
  "menura_20_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_21_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_20_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_22_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_23_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_24_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_23_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_25_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_22_scan"
    GROUP BY 1
  ),
  "menura_26_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_24_filter"
    GROUP BY 1
  ),
  "menura_27_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_21_filter" AS "menura_row"
    JOIN "menura_25_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_26_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_28_aggregate" AS (
    SELECT
      CAST(CASE WHEN coalesce(count("SAL"), 0) = 0 THEN NULL ELSE toFloat64(sum("SAL")) / toFloat64(count("SAL")) END AS Nullable(Float64)) AS "metric_1_component_1"
    FROM "menura_27_semijoin"
  ),
  "menura_29_project" AS (
    SELECT
      "metric_1_component_1" AS "amount"
    FROM "menura_28_aggregate"
  ),
  "menura_30_project" AS (
    SELECT
      "amount" AS "amount"
    FROM "menura_29_project"
  ),
  "menura_31_concatenate" AS (
    SELECT
      "amount"
    FROM "menura_19_project"
    UNION ALL
    SELECT
      "amount"
    FROM "menura_30_project"
  ),
  "menura_32_project" AS (
    SELECT
      "amount" AS "AMOUNT"
    FROM "menura_31_concatenate"
  ),
  "menura_33_project" AS (
    SELECT
      "AMOUNT" AS "AMOUNT",
      "AMOUNT" AS "menura.dimension_1"
    FROM "menura_32_project"
  ),
  "menura_34_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_33_project"
  ),
  "menura_35_project" AS (
    SELECT
      "dimension_1" AS "amount"
    FROM "menura_34_project"
  ),
  "menura_36_sort" AS (
    SELECT
      "amount"
    FROM "menura_35_project"
    ORDER BY "amount" IS NULL ASC NULLS LAST, isNaN("amount") ASC NULLS LAST, "amount" ASC NULLS LAST
  )
SELECT
  "amount"
FROM "menura_36_sort"
ORDER BY "amount" IS NULL ASC NULLS LAST, isNaN("amount") ASC NULLS LAST, "amount" ASC NULLS LAST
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