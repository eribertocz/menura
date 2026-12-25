WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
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
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" < {p1:Int64}
  ),
  "menura_10_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_9_filter"
    GROUP BY 1, 2
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "dimension_2" AS "dimension_2",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_10_aggregate"
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "menura.key_1" AS "menura.key_1",
      "menura.key_2" AS "menura.key_2",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "menura.key_3",
      accurateCast({p3:Int64}, 'Nullable(Int64)') AS "menura.key_4",
      "menura.measure_1" AS "menura.measure_1",
      accurateCast({p4:Int64}, 'Nullable(Int64)') AS "menura.grouping_1"
    FROM "menura_12_project"
  ),
  "menura_14_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_15_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_14_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_16_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_17_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_18_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_17_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_19_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_scan"
    GROUP BY 1
  ),
  "menura_20_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_18_filter"
    GROUP BY 1
  ),
  "menura_21_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_15_filter" AS "menura_row"
    JOIN "menura_19_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_20_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_22_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_21_semijoin"
    WHERE "DEPTNO" < {p1:Int64}
  ),
  "menura_23_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_22_filter"
    GROUP BY 1
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_23_aggregate"
  ),
  "menura_25_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_24_project"
  ),
  "menura_26_project" AS (
    SELECT
      "menura.key_1" AS "menura.key_1",
      CAST(NULL AS Nullable(String)) AS "menura.key_2",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "menura.key_3",
      accurateCast({p5:Int64}, 'Nullable(Int64)') AS "menura.key_4",
      "menura.measure_1" AS "menura.measure_1",
      accurateCast({p6:Int64}, 'Nullable(Int64)') AS "menura.grouping_1"
    FROM "menura_25_project"
  ),
  "menura_27_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_28_filter" AS (
    SELECT
      "DEPTNO",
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
      "menura_row"."SAL" AS "SAL"
    FROM "menura_28_filter" AS "menura_row"
    JOIN "menura_32_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_33_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_35_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_34_semijoin"
    WHERE "DEPTNO" < {p1:Int64}
  ),
  "menura_36_aggregate" AS (
    SELECT
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_35_filter"
  ),
  "menura_37_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_36_aggregate"
  ),
  "menura_38_project" AS (
    SELECT
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_37_project"
  ),
  "menura_39_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "menura.key_1",
      CAST(NULL AS Nullable(String)) AS "menura.key_2",
      accurateCast({p7:Int64}, 'Nullable(Int64)') AS "menura.key_3",
      accurateCast({p5:Int64}, 'Nullable(Int64)') AS "menura.key_4",
      "menura.measure_1" AS "menura.measure_1",
      accurateCast({p8:Int64}, 'Nullable(Int64)') AS "menura.grouping_1"
    FROM "menura_38_project"
  ),
  "menura_40_concatenate" AS (
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.key_3",
      "menura.key_4",
      "menura.measure_1",
      "menura.grouping_1"
    FROM "menura_13_project"
    UNION ALL
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.key_3",
      "menura.key_4",
      "menura.measure_1",
      "menura.grouping_1"
    FROM "menura_26_project"
    UNION ALL
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.key_3",
      "menura.key_4",
      "menura.measure_1",
      "menura.grouping_1"
    FROM "menura_39_project"
  ),
  "menura_41_project" AS (
    SELECT
      "menura.grouping_1" AS "MENURA.GROUPING_1",
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.key_2" AS "MENURA.KEY_2",
      "menura.key_3" AS "MENURA.KEY_3",
      "menura.key_4" AS "MENURA.KEY_4",
      "menura.measure_1" AS "MENURA.MEASURE_1"
    FROM "menura_40_concatenate"
  ),
  "menura_42_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_43_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_42_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_44_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_45_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_46_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_45_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_47_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_44_scan"
    GROUP BY 1
  ),
  "menura_48_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_46_filter"
    GROUP BY 1
  ),
  "menura_49_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_43_filter" AS "menura_row"
    JOIN "menura_47_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_48_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_50_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_49_semijoin"
    WHERE "DEPTNO" < {p1:Int64}
  ),
  "menura_51_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2"
    FROM "menura_50_filter"
  ),
  "menura_52_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2"
    FROM "menura_51_project"
  ),
  "menura_53_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.key_2" AS "MENURA.KEY_2"
    FROM "menura_52_project"
  ),
  "menura_54_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "MENURA.KEY_2" AS "dimension_2",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_53_project"
    GROUP BY 1, 2
  ),
  "menura_55_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "dimension_2" AS "dimension_2",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_54_aggregate"
  ),
  "menura_56_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_55_project"
  ),
  "menura_57_project" AS (
    SELECT
      "menura.key_1" AS "menura.key_1",
      "menura.key_2" AS "menura.key_2",
      accurateCast({p9:Int64}, 'Nullable(Int64)') AS "menura.key_3",
      accurateCast({p10:Int64}, 'Nullable(Int64)') AS "menura.key_4",
      "menura.raw_1" AS "menura.raw_1"
    FROM "menura_56_project"
  ),
  "menura_58_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_59_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_58_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_60_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_61_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_60_scan"
    GROUP BY 1
  ),
  "menura_62_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_46_filter"
    GROUP BY 1
  ),
  "menura_63_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_59_filter" AS "menura_row"
    JOIN "menura_61_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_62_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_64_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_63_semijoin"
    WHERE "DEPTNO" < {p1:Int64}
  ),
  "menura_65_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2"
    FROM "menura_64_filter"
  ),
  "menura_66_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2"
    FROM "menura_65_project"
  ),
  "menura_67_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1"
    FROM "menura_66_project"
  ),
  "menura_68_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_67_project"
    GROUP BY 1
  ),
  "menura_69_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_68_aggregate"
  ),
  "menura_70_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_69_project"
  ),
  "menura_71_project" AS (
    SELECT
      "menura.key_1" AS "menura.key_1",
      CAST(NULL AS Nullable(String)) AS "menura.key_2",
      accurateCast({p9:Int64}, 'Nullable(Int64)') AS "menura.key_3",
      accurateCast({p11:Int64}, 'Nullable(Int64)') AS "menura.key_4",
      "menura.raw_1" AS "menura.raw_1"
    FROM "menura_70_project"
  ),
  "menura_72_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_73_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_72_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_74_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_75_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_74_scan"
    GROUP BY 1
  ),
  "menura_76_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_46_filter"
    GROUP BY 1
  ),
  "menura_77_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_73_filter" AS "menura_row"
    JOIN "menura_75_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_76_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_78_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_77_semijoin"
    WHERE "DEPTNO" < {p1:Int64}
  ),
  "menura_79_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2"
    FROM "menura_78_filter"
  ),
  "menura_80_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2"
    FROM "menura_79_project"
  ),
  "menura_81_aggregate" AS (
    SELECT
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_80_project"
  ),
  "menura_82_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_81_aggregate"
  ),
  "menura_83_project" AS (
    SELECT
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_82_project"
  ),
  "menura_84_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "menura.key_1",
      CAST(NULL AS Nullable(String)) AS "menura.key_2",
      accurateCast({p12:Int64}, 'Nullable(Int64)') AS "menura.key_3",
      accurateCast({p11:Int64}, 'Nullable(Int64)') AS "menura.key_4",
      "menura.raw_1" AS "menura.raw_1"
    FROM "menura_83_project"
  ),
  "menura_85_concatenate" AS (
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.key_3",
      "menura.key_4",
      "menura.raw_1"
    FROM "menura_57_project"
    UNION ALL
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.key_3",
      "menura.key_4",
      "menura.raw_1"
    FROM "menura_71_project"
    UNION ALL
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.key_3",
      "menura.key_4",
      "menura.raw_1"
    FROM "menura_84_project"
  ),
  "menura_86_project" AS (
    SELECT
      "menura.key_1" AS "$RAW.MENURA.KEY_1",
      "menura.key_2" AS "$RAW.MENURA.KEY_2",
      "menura.key_3" AS "$RAW.MENURA.KEY_3",
      "menura.key_4" AS "$RAW.MENURA.KEY_4",
      "menura.raw_1" AS "$RAW.MENURA.RAW_1"
    FROM "menura_85_concatenate"
  ),
  "menura_87_join" AS (
    SELECT
      "MENURA.GROUPING_1",
      "MENURA.KEY_1",
      "MENURA.KEY_2",
      "MENURA.KEY_3",
      "MENURA.KEY_4",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.KEY_2",
      "$RAW.MENURA.KEY_3",
      "$RAW.MENURA.KEY_4",
      "$RAW.MENURA.RAW_1"
    FROM "menura_41_project"
    CROSS JOIN "menura_86_project"
    WHERE (((coalesce("MENURA.KEY_1" = "$RAW.MENURA.KEY_1", "MENURA.KEY_1" IS NULL AND "$RAW.MENURA.KEY_1" IS NULL)) AND (coalesce("MENURA.KEY_2" = "$RAW.MENURA.KEY_2", "MENURA.KEY_2" IS NULL AND "$RAW.MENURA.KEY_2" IS NULL))) AND (coalesce("MENURA.KEY_3" = "$RAW.MENURA.KEY_3", "MENURA.KEY_3" IS NULL AND "$RAW.MENURA.KEY_3" IS NULL))) AND (coalesce("MENURA.KEY_4" = "$RAW.MENURA.KEY_4", "MENURA.KEY_4" IS NULL AND "$RAW.MENURA.KEY_4" IS NULL))
  ),
  "menura_88_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "MENURA.KEY_2" AS "dimension_2",
      "MENURA.MEASURE_1" AS "dimension_3",
      "$RAW.MENURA.RAW_1" AS "dimension_4",
      "MENURA.GROUPING_1" AS "dimension_5"
    FROM "menura_87_join"
  ),
  "menura_89_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "job",
      "dimension_3" AS "payroll",
      "dimension_4" AS "staff",
      "dimension_5" AS "g"
    FROM "menura_88_project"
  ),
  "menura_90_sort" AS (
    SELECT
      "deptno",
      "job",
      "payroll",
      "staff",
      "g"
    FROM "menura_89_project"
    ORDER BY "g" ASC NULLS LAST, "deptno" ASC NULLS LAST, "job" ASC NULLS LAST
  )
SELECT
  "deptno",
  "job",
  "payroll",
  "staff",
  "g"
FROM "menura_90_sort"
ORDER BY "g" ASC NULLS LAST, "deptno" ASC NULLS LAST, "job" ASC NULLS LAST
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