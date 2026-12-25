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
      "JOB",
      "SAL",
      "menura.row_identity",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_8_semijoin"
    CROSS JOIN "menura_19_project"
  ),
  "menura_21_filter" AS (
    SELECT
      "JOB",
      "SAL",
      "menura.row_identity"
    FROM "menura_20_join"
    WHERE CASE WHEN toFloat64("SAL") IS NULL OR "$1.MENURA_SUBQUERY_VALUE" IS NULL THEN NULL ELSE (isNaN(toFloat64("SAL")), if(isNaN(toFloat64("SAL")), 0, toFloat64("SAL"))) > (isNaN("$1.MENURA_SUBQUERY_VALUE"), if(isNaN("$1.MENURA_SUBQUERY_VALUE"), 0, "$1.MENURA_SUBQUERY_VALUE")) END
  ),
  "menura_22_deduplicate" AS (
    SELECT
      "JOB",
      "SAL"
    FROM "menura_21_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "JOB", "menura.row_identity") = 1
  ),
  "menura_23_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_22_deduplicate"
    GROUP BY 1
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_23_aggregate"
  ),
  "menura_25_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.measure_1" AS "MENURA.MEASURE_1"
    FROM "menura_24_project"
  ),
  "menura_26_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_27_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
    FROM "menura_26_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_28_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_29_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_30_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_29_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_31_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_28_scan"
    GROUP BY 1
  ),
  "menura_32_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_30_filter"
    GROUP BY 1
  ),
  "menura_33_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_27_filter" AS "menura_row"
    JOIN "menura_31_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_32_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_34_join" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_33_semijoin"
    CROSS JOIN "menura_19_project"
  ),
  "menura_35_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_34_join"
    WHERE CASE WHEN toFloat64("SAL") IS NULL OR "$1.MENURA_SUBQUERY_VALUE" IS NULL THEN NULL ELSE (isNaN(toFloat64("SAL")), if(isNaN(toFloat64("SAL")), 0, toFloat64("SAL"))) > (isNaN("$1.MENURA_SUBQUERY_VALUE"), if(isNaN("$1.MENURA_SUBQUERY_VALUE"), 0, "$1.MENURA_SUBQUERY_VALUE")) END
  ),
  "menura_36_project" AS (
    SELECT
      "JOB" AS "dimension_1"
    FROM "menura_35_filter"
  ),
  "menura_37_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1"
    FROM "menura_36_project"
  ),
  "menura_38_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1"
    FROM "menura_37_project"
  ),
  "menura_39_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_38_project"
    GROUP BY 1
  ),
  "menura_40_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_39_aggregate"
  ),
  "menura_41_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_40_project"
  ),
  "menura_42_project" AS (
    SELECT
      "menura.key_1" AS "$RAW.MENURA.KEY_1",
      "menura.raw_1" AS "$RAW.MENURA.RAW_1"
    FROM "menura_41_project"
  ),
  "menura_43_join" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.RAW_1"
    FROM "menura_25_project"
    CROSS JOIN "menura_42_project"
    WHERE coalesce("MENURA.KEY_1" = "$RAW.MENURA.KEY_1", "MENURA.KEY_1" IS NULL AND "$RAW.MENURA.KEY_1" IS NULL)
  ),
  "menura_44_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_45_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_44_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_46_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_47_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_48_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_47_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_49_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_46_scan"
    GROUP BY 1
  ),
  "menura_50_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_48_filter"
    GROUP BY 1
  ),
  "menura_51_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_45_filter" AS "menura_row"
    JOIN "menura_49_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_50_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_52_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_51_semijoin"
    GROUP BY 1
  ),
  "menura_53_project" AS (
    SELECT
      "dimension_1" AS "MENURA_KEY_1",
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_52_aggregate"
  ),
  "menura_54_project" AS (
    SELECT
      "MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_53_project"
  ),
  "menura_55_join" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.RAW_1",
      "$1.MENURA_KEY_1",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_43_join"
    LEFT JOIN "menura_54_project" ON "$1.MENURA_KEY_1" = "MENURA.KEY_1"
  ),
  "menura_56_project" AS (
    SELECT
      "MENURA.KEY_1" AS "MENURA.KEY_1",
      "MENURA.MEASURE_1" AS "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1" AS "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.RAW_1" AS "$RAW.MENURA.RAW_1",
      "$1.MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      accurateCast(accurateCast(coalesce(accurateCast("$1.MENURA_SUBQUERY_VALUE", 'Nullable(Int64)'), accurateCast({p1:Int64}, 'Nullable(Int64)')), 'Nullable(Int64)'), 'Nullable(Int64)') AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_55_join"
  ),
  "menura_57_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "$RAW.MENURA.RAW_1" AS "dimension_2",
      "MENURA.MEASURE_1" AS "dimension_3",
      "$1.MENURA_SUBQUERY_VALUE" AS "dimension_4"
    FROM "menura_56_project"
  ),
  "menura_58_project" AS (
    SELECT
      "dimension_1" AS "job",
      "dimension_2" AS "above_average",
      "dimension_3" AS "payroll",
      "dimension_4" AS "staff"
    FROM "menura_57_project"
  ),
  "menura_59_sort" AS (
    SELECT
      "job",
      "above_average",
      "payroll",
      "staff"
    FROM "menura_58_project"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job",
  "above_average",
  "payroll",
  "staff"
FROM "menura_59_sort"
ORDER BY "job" ASC NULLS LAST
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