WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "mgr" AS "MGR",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "MGR",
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
      "menura_row"."MGR" AS "MGR",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_aggregate" AS (
    SELECT
      "MGR" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_8_semijoin"
    GROUP BY 1
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_10_project"
  ),
  "menura_12_project" AS (
    SELECT
      "menura.key_1" AS "menura.key_1",
      accurateCast({p1:Int64}, 'Nullable(Int64)') AS "menura.key_2",
      "menura.measure_1" AS "menura.measure_1",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "menura.grouping_1"
    FROM "menura_11_project"
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_14_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_13_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_16_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_17_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_16_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_18_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_15_scan"
    GROUP BY 1
  ),
  "menura_19_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_17_filter"
    GROUP BY 1
  ),
  "menura_20_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_14_filter" AS "menura_row"
    JOIN "menura_18_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_19_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_21_aggregate" AS (
    SELECT
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_20_semijoin"
  ),
  "menura_22_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_21_aggregate"
  ),
  "menura_23_project" AS (
    SELECT
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_22_project"
  ),
  "menura_24_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "menura.key_1",
      accurateCast({p3:Int64}, 'Nullable(Int64)') AS "menura.key_2",
      "menura.measure_1" AS "menura.measure_1",
      accurateCast({p4:Int64}, 'Nullable(Int64)') AS "menura.grouping_1"
    FROM "menura_23_project"
  ),
  "menura_25_concatenate" AS (
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.measure_1",
      "menura.grouping_1"
    FROM "menura_12_project"
    UNION ALL
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.measure_1",
      "menura.grouping_1"
    FROM "menura_24_project"
  ),
  "menura_26_project" AS (
    SELECT
      "menura.grouping_1" AS "MENURA.GROUPING_1",
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.key_2" AS "MENURA.KEY_2",
      "menura.measure_1" AS "MENURA.MEASURE_1"
    FROM "menura_25_concatenate"
  ),
  "menura_27_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "mgr" AS "MGR",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_28_filter" AS (
    SELECT
      "DEPTNO",
      "MGR",
      "SAL"
    FROM "menura_27_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_29_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_30_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_31_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_30_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_32_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_29_scan"
    GROUP BY 1
  ),
  "menura_33_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_31_filter"
    GROUP BY 1
  ),
  "menura_34_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."MGR" AS "MGR",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_28_filter" AS "menura_row"
    JOIN "menura_32_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_33_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_35_project" AS (
    SELECT
      "MGR" AS "dimension_1",
      "SAL" AS "dimension_2"
    FROM "menura_34_semijoin"
  ),
  "menura_36_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.value_2_1"
    FROM "menura_35_project"
  ),
  "menura_37_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.value_2_1" AS "MENURA.VALUE_2_1"
    FROM "menura_36_project"
  ),
  "menura_38_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1",
      CAST(sumOrNull("MENURA.VALUE_2_1") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_37_project"
    GROUP BY 1
  ),
  "menura_39_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_2_component_1" AS "metric_2_component_1"
    FROM "menura_38_aggregate"
  ),
  "menura_40_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1",
      "metric_2_component_1" AS "menura.raw_2"
    FROM "menura_39_project"
  ),
  "menura_41_project" AS (
    SELECT
      "menura.key_1" AS "menura.key_1",
      accurateCast({p5:Int64}, 'Nullable(Int64)') AS "menura.key_2",
      "menura.raw_1" AS "menura.raw_1",
      "menura.raw_2" AS "menura.raw_2"
    FROM "menura_40_project"
  ),
  "menura_42_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "mgr" AS "MGR",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_43_filter" AS (
    SELECT
      "DEPTNO",
      "MGR",
      "SAL"
    FROM "menura_42_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_44_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_45_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_44_scan"
    GROUP BY 1
  ),
  "menura_46_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_31_filter"
    GROUP BY 1
  ),
  "menura_47_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."MGR" AS "MGR",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_43_filter" AS "menura_row"
    JOIN "menura_45_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_46_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_48_project" AS (
    SELECT
      "MGR" AS "dimension_1",
      "SAL" AS "dimension_2"
    FROM "menura_47_semijoin"
  ),
  "menura_49_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.value_2_1"
    FROM "menura_48_project"
  ),
  "menura_50_project" AS (
    SELECT
      "menura.value_2_1" AS "MENURA.VALUE_2_1"
    FROM "menura_49_project"
  ),
  "menura_51_aggregate" AS (
    SELECT
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1",
      CAST(sumOrNull("MENURA.VALUE_2_1") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_50_project"
  ),
  "menura_52_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_2_component_1" AS "metric_2_component_1"
    FROM "menura_51_aggregate"
  ),
  "menura_53_project" AS (
    SELECT
      "metric_1_component_1" AS "menura.raw_1",
      "metric_2_component_1" AS "menura.raw_2"
    FROM "menura_52_project"
  ),
  "menura_54_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "menura.key_1",
      accurateCast({p6:Int64}, 'Nullable(Int64)') AS "menura.key_2",
      "menura.raw_1" AS "menura.raw_1",
      "menura.raw_2" AS "menura.raw_2"
    FROM "menura_53_project"
  ),
  "menura_55_concatenate" AS (
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.raw_1",
      "menura.raw_2"
    FROM "menura_41_project"
    UNION ALL
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.raw_1",
      "menura.raw_2"
    FROM "menura_54_project"
  ),
  "menura_56_project" AS (
    SELECT
      "menura.key_1" AS "$RAW.MENURA.KEY_1",
      "menura.key_2" AS "$RAW.MENURA.KEY_2",
      "menura.raw_1" AS "$RAW.MENURA.RAW_1",
      "menura.raw_2" AS "$RAW.MENURA.RAW_2"
    FROM "menura_55_concatenate"
  ),
  "menura_57_join" AS (
    SELECT
      "MENURA.GROUPING_1",
      "MENURA.KEY_1",
      "MENURA.KEY_2",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.KEY_2",
      "$RAW.MENURA.RAW_1",
      "$RAW.MENURA.RAW_2"
    FROM "menura_26_project"
    CROSS JOIN "menura_56_project"
    WHERE (coalesce("MENURA.KEY_1" = "$RAW.MENURA.KEY_1", "MENURA.KEY_1" IS NULL AND "$RAW.MENURA.KEY_1" IS NULL)) AND (coalesce("MENURA.KEY_2" = "$RAW.MENURA.KEY_2", "MENURA.KEY_2" IS NULL AND "$RAW.MENURA.KEY_2" IS NULL))
  ),
  "menura_58_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "MENURA.MEASURE_1" AS "dimension_2",
      "$RAW.MENURA.RAW_1" AS "dimension_3",
      "$RAW.MENURA.RAW_2" AS "dimension_4",
      "MENURA.GROUPING_1" AS "dimension_5"
    FROM "menura_57_join"
  ),
  "menura_59_project" AS (
    SELECT
      "dimension_1" AS "mgr",
      "dimension_2" AS "payroll",
      "dimension_3" AS "staff",
      "dimension_4" AS "paid",
      "dimension_5" AS "subtotal"
    FROM "menura_58_project"
  ),
  "menura_60_sort" AS (
    SELECT
      "mgr",
      "payroll",
      "staff",
      "paid",
      "subtotal"
    FROM "menura_59_project"
    ORDER BY "subtotal" ASC NULLS LAST, "mgr" ASC NULLS LAST
  )
SELECT
  "mgr",
  "payroll",
  "staff",
  "paid",
  "subtotal"
FROM "menura_60_sort"
ORDER BY "subtotal" ASC NULLS LAST, "mgr" ASC NULLS LAST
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