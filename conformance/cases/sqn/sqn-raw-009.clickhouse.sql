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
      CAST(CASE WHEN coalesce(count("SAL"), 0) = 0 THEN NULL ELSE toFloat64(sum("SAL")) / toFloat64(count("SAL")) END AS Nullable(Float64)) AS "metric_1_component_1"
    FROM "menura_16_semijoin"
  ),
  "menura_18_project" AS (
    SELECT
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_17_aggregate"
  ),
  "menura_19_project" AS (
    SELECT
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_18_project"
  ),
  "menura_20_join" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_8_semijoin"
    CROSS JOIN "menura_19_project"
  ),
  "menura_21_filter" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_20_join"
    WHERE CASE WHEN toFloat64("SAL") IS NULL OR "$1.MENURA_SUBQUERY_VALUE" IS NULL THEN NULL ELSE (isNaN(toFloat64("SAL")), if(isNaN(toFloat64("SAL")), 0, toFloat64("SAL"))) > (isNaN("$1.MENURA_SUBQUERY_VALUE"), if(isNaN("$1.MENURA_SUBQUERY_VALUE"), 0, "$1.MENURA_SUBQUERY_VALUE")) END
  ),
  "menura_22_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1"
    FROM "menura_21_filter"
  ),
  "menura_23_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1"
    FROM "menura_22_project"
  ),
  "menura_24_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1"
    FROM "menura_23_project"
  ),
  "menura_25_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_24_project"
    GROUP BY 1
  ),
  "menura_26_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_25_aggregate"
  ),
  "menura_27_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_26_project"
  ),
  "menura_28_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.raw_1" AS "MENURA.RAW_1"
    FROM "menura_27_project"
  ),
  "menura_29_scan" AS (
    SELECT
      TRUE AS "menura.source."
    FROM "hr"."dept"
  ),
  "menura_30_filter" AS (
    SELECT
      TRUE AS "menura.row"
    FROM "menura_29_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_31_aggregate" AS (
    SELECT
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_30_filter"
  ),
  "menura_32_project" AS (
    SELECT
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_31_aggregate"
  ),
  "menura_33_project" AS (
    SELECT
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_32_project"
  ),
  "menura_34_join" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.RAW_1",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_28_project"
    CROSS JOIN "menura_33_project"
  ),
  "menura_35_project" AS (
    SELECT
      "MENURA.KEY_1" AS "MENURA.KEY_1",
      "MENURA.RAW_1" AS "MENURA.RAW_1",
      accurateCast(accurateCast(coalesce(accurateCast("$1.MENURA_SUBQUERY_VALUE", 'Nullable(Int64)'), accurateCast({p1:Int64}, 'Nullable(Int64)')), 'Nullable(Int64)'), 'Nullable(Int64)') AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_34_join"
  ),
  "menura_36_filter" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.RAW_1",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_35_project"
    WHERE "MENURA.RAW_1" < (accurateCast(toInt256("$1.MENURA_SUBQUERY_VALUE") - toInt256({p2:Int64}), 'Nullable(Int128)'))
  ),
  "menura_37_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "MENURA.RAW_1" AS "dimension_2"
    FROM "menura_36_filter"
  ),
  "menura_38_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "above_average"
    FROM "menura_37_project"
  ),
  "menura_39_sort" AS (
    SELECT
      "deptno",
      "above_average"
    FROM "menura_38_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "above_average"
FROM "menura_39_sort"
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