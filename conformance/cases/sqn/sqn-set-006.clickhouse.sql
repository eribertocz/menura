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
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_17_project"
  ),
  "menura_19_project" AS (
    SELECT
      "menura.raw_1" AS "MENURA.RAW_1"
    FROM "menura_18_project"
  ),
  "menura_20_project" AS (
    SELECT
      "MENURA.RAW_1" AS "MENURA.RAW_1",
      CAST({p1:String} AS Nullable(String)) AS "menura.dimension_1"
    FROM "menura_19_project"
  ),
  "menura_21_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      "MENURA.RAW_1" AS "dimension_2"
    FROM "menura_20_project"
  ),
  "menura_22_project" AS (
    SELECT
      "dimension_1" AS "metric",
      "dimension_2" AS "amount"
    FROM "menura_21_project"
  ),
  "menura_23_project" AS (
    SELECT
      "metric" AS "metric",
      "amount" AS "amount"
    FROM "menura_22_project"
  ),
  "menura_24_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_25_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_24_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_26_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_27_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_28_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_27_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_29_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_26_scan"
    GROUP BY 1
  ),
  "menura_30_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_28_filter"
    GROUP BY 1
  ),
  "menura_31_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_25_filter" AS "menura_row"
    JOIN "menura_29_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_30_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_32_aggregate" AS (
    SELECT
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_31_semijoin"
  ),
  "menura_33_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_2_component_1" AS "metric_2_component_1"
    FROM "menura_32_aggregate"
  ),
  "menura_34_project" AS (
    SELECT
      "metric_1_component_1" AS "menura.measure_1",
      "metric_2_component_1" AS "menura.measure_2"
    FROM "menura_33_project"
  ),
  "menura_35_project" AS (
    SELECT
      "menura.measure_1" AS "MENURA.MEASURE_1",
      "menura.measure_2" AS "MENURA.MEASURE_2"
    FROM "menura_34_project"
  ),
  "menura_36_project" AS (
    SELECT
      "MENURA.MEASURE_1" AS "MENURA.MEASURE_1",
      "MENURA.MEASURE_2" AS "MENURA.MEASURE_2",
      CAST({p2:String} AS Nullable(String)) AS "menura.dimension_1",
      CAST(CASE WHEN toFloat64("MENURA.MEASURE_2") = 0 THEN NULL ELSE toFloat64("MENURA.MEASURE_1") / toFloat64("MENURA.MEASURE_2") END AS Nullable(Float64)) AS "menura.dimension_2"
    FROM "menura_35_project"
  ),
  "menura_37_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      "menura.dimension_2" AS "dimension_2"
    FROM "menura_36_project"
  ),
  "menura_38_project" AS (
    SELECT
      "dimension_1" AS "menura.column_1",
      "dimension_2" AS "menura.column_2"
    FROM "menura_37_project"
  ),
  "menura_39_project" AS (
    SELECT
      "menura.column_1" AS "metric",
      "menura.column_2" AS "amount"
    FROM "menura_38_project"
  ),
  "menura_40_concatenate" AS (
    SELECT
      "metric",
      "amount"
    FROM "menura_23_project"
    UNION ALL
    SELECT
      "metric",
      "amount"
    FROM "menura_39_project"
  ),
  "menura_41_project" AS (
    SELECT
      "amount" AS "AMOUNT",
      "metric" AS "METRIC"
    FROM "menura_40_concatenate"
  ),
  "menura_42_project" AS (
    SELECT
      "AMOUNT" AS "AMOUNT",
      "METRIC" AS "METRIC",
      "METRIC" AS "menura.dimension_1",
      "AMOUNT" AS "menura.dimension_2"
    FROM "menura_41_project"
  ),
  "menura_43_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      "menura.dimension_2" AS "dimension_2"
    FROM "menura_42_project"
  ),
  "menura_44_project" AS (
    SELECT
      "dimension_1" AS "metric",
      "dimension_2" AS "amount"
    FROM "menura_43_project"
  ),
  "menura_45_sort" AS (
    SELECT
      "metric",
      "amount"
    FROM "menura_44_project"
    ORDER BY "metric" ASC NULLS LAST
  )
SELECT
  "metric",
  "amount"
FROM "menura_45_sort"
ORDER BY "metric" ASC NULLS LAST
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