WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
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
      "menura_row"."JOB" AS "JOB"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" = {p1:Int64}
  ),
  "menura_10_project" AS (
    SELECT
      "JOB" AS "dimension_1"
    FROM "menura_9_filter"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "job"
    FROM "menura_10_project"
  ),
  "menura_12_project" AS (
    SELECT
      "job" AS "job"
    FROM "menura_11_project"
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_14_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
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
      "menura_row"."JOB" AS "JOB"
    FROM "menura_14_filter" AS "menura_row"
    JOIN "menura_18_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_19_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_21_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_20_semijoin"
    WHERE "DEPTNO" = {p2:Int64}
  ),
  "menura_22_project" AS (
    SELECT
      "JOB" AS "dimension_1"
    FROM "menura_21_filter"
  ),
  "menura_23_project" AS (
    SELECT
      "dimension_1" AS "job"
    FROM "menura_22_project"
  ),
  "menura_24_project" AS (
    SELECT
      "job" AS "job"
    FROM "menura_23_project"
  ),
  "menura_25_concatenate" AS (
    SELECT
      "job"
    FROM "menura_12_project"
    UNION ALL
    SELECT
      "job"
    FROM "menura_24_project"
  ),
  "menura_26_project" AS (
    SELECT
      "job" AS "JOB"
    FROM "menura_25_concatenate"
  ),
  "menura_27_project" AS (
    SELECT
      "JOB" AS "JOB",
      "JOB" AS "menura.dimension_1"
    FROM "menura_26_project"
  ),
  "menura_28_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_27_project"
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "job"
    FROM "menura_28_project"
  ),
  "menura_30_project" AS (
    SELECT
      "job" AS "job"
    FROM "menura_29_project"
  ),
  "menura_31_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_32_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_31_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_33_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_34_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_35_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_34_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_36_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_33_scan"
    GROUP BY 1
  ),
  "menura_37_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_35_filter"
    GROUP BY 1
  ),
  "menura_38_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_32_filter" AS "menura_row"
    JOIN "menura_36_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_37_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_39_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_38_semijoin"
    WHERE "DEPTNO" = {p3:Int64}
  ),
  "menura_40_project" AS (
    SELECT
      "JOB" AS "dimension_1"
    FROM "menura_39_filter"
  ),
  "menura_41_project" AS (
    SELECT
      "dimension_1" AS "job"
    FROM "menura_40_project"
  ),
  "menura_42_project" AS (
    SELECT
      "job" AS "job"
    FROM "menura_41_project"
  ),
  "menura_43_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_44_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_43_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_45_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_46_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_47_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_46_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_48_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_45_scan"
    GROUP BY 1
  ),
  "menura_49_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_47_filter"
    GROUP BY 1
  ),
  "menura_50_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_44_filter" AS "menura_row"
    JOIN "menura_48_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_49_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_51_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_50_semijoin"
    WHERE "DEPTNO" = {p4:Int64}
  ),
  "menura_52_project" AS (
    SELECT
      "JOB" AS "dimension_1"
    FROM "menura_51_filter"
  ),
  "menura_53_project" AS (
    SELECT
      "dimension_1" AS "job"
    FROM "menura_52_project"
  ),
  "menura_54_project" AS (
    SELECT
      "job" AS "job"
    FROM "menura_53_project"
  ),
  "menura_55_setoperation" AS (
    SELECT
      "job"
    FROM "menura_42_project"
    INTERSECT DISTINCT
    SELECT
      "job"
    FROM "menura_54_project"
  ),
  "menura_56_project" AS (
    SELECT
      "job" AS "JOB"
    FROM "menura_55_setoperation"
  ),
  "menura_57_project" AS (
    SELECT
      "JOB" AS "JOB",
      "JOB" AS "menura.dimension_1"
    FROM "menura_56_project"
  ),
  "menura_58_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_57_project"
  ),
  "menura_59_project" AS (
    SELECT
      "dimension_1" AS "job"
    FROM "menura_58_project"
  ),
  "menura_60_project" AS (
    SELECT
      "job" AS "job"
    FROM "menura_59_project"
  ),
  "menura_61_setoperation" AS (
    SELECT
      "job"
    FROM "menura_30_project"
    UNION DISTINCT
    SELECT
      "job"
    FROM "menura_60_project"
  ),
  "menura_62_project" AS (
    SELECT
      "job" AS "JOB"
    FROM "menura_61_setoperation"
  ),
  "menura_63_project" AS (
    SELECT
      "JOB" AS "JOB",
      "JOB" AS "menura.dimension_1"
    FROM "menura_62_project"
  ),
  "menura_64_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_63_project"
  ),
  "menura_65_project" AS (
    SELECT
      "dimension_1" AS "job"
    FROM "menura_64_project"
  ),
  "menura_66_sort" AS (
    SELECT
      "job"
    FROM "menura_65_project"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job"
FROM "menura_66_sort"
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