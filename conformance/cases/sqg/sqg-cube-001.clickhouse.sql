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
  "menura_10_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_9_filter"
    GROUP BY 1, 2
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "job",
      "metric_1_component_1" AS "n"
    FROM "menura_10_aggregate"
  ),
  "menura_12_project" AS (
    SELECT
      "deptno" AS "deptno",
      "job" AS "job",
      "n" AS "n"
    FROM "menura_11_project"
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_14_filter" AS (
    SELECT
      "DEPTNO"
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
      "menura_row"."DEPTNO" AS "DEPTNO"
    FROM "menura_14_filter" AS "menura_row"
    JOIN "menura_18_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_19_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_21_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_20_semijoin"
    WHERE "DEPTNO" = {p1:Int64}
  ),
  "menura_22_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_21_filter"
    GROUP BY 1
  ),
  "menura_23_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "n"
    FROM "menura_22_aggregate"
  ),
  "menura_24_project" AS (
    SELECT
      "deptno" AS "deptno",
      CAST(NULL AS Nullable(String)) AS "job",
      "n" AS "n"
    FROM "menura_23_project"
  ),
  "menura_25_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_26_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_25_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_27_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_28_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_29_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_28_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_30_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_27_scan"
    GROUP BY 1
  ),
  "menura_31_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_29_filter"
    GROUP BY 1
  ),
  "menura_32_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_26_filter" AS "menura_row"
    JOIN "menura_30_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_31_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_33_filter" AS (
    SELECT
      "JOB"
    FROM "menura_32_semijoin"
    WHERE "DEPTNO" = {p1:Int64}
  ),
  "menura_34_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_33_filter"
    GROUP BY 1
  ),
  "menura_35_project" AS (
    SELECT
      "dimension_1" AS "job",
      "metric_1_component_1" AS "n"
    FROM "menura_34_aggregate"
  ),
  "menura_36_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "deptno",
      "job" AS "job",
      "n" AS "n"
    FROM "menura_35_project"
  ),
  "menura_37_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_38_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_37_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_39_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_40_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_41_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_40_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_42_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_39_scan"
    GROUP BY 1
  ),
  "menura_43_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_41_filter"
    GROUP BY 1
  ),
  "menura_44_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO"
    FROM "menura_38_filter" AS "menura_row"
    JOIN "menura_42_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_43_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_45_filter" AS (
    SELECT
      TRUE AS "menura.row"
    FROM "menura_44_semijoin"
    WHERE "DEPTNO" = {p1:Int64}
  ),
  "menura_46_aggregate" AS (
    SELECT
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_45_filter"
  ),
  "menura_47_project" AS (
    SELECT
      "metric_1_component_1" AS "n"
    FROM "menura_46_aggregate"
  ),
  "menura_48_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "deptno",
      CAST(NULL AS Nullable(String)) AS "job",
      "n" AS "n"
    FROM "menura_47_project"
  ),
  "menura_49_concatenate" AS (
    SELECT
      "deptno",
      "job",
      "n"
    FROM "menura_12_project"
    UNION ALL
    SELECT
      "deptno",
      "job",
      "n"
    FROM "menura_24_project"
    UNION ALL
    SELECT
      "deptno",
      "job",
      "n"
    FROM "menura_36_project"
    UNION ALL
    SELECT
      "deptno",
      "job",
      "n"
    FROM "menura_48_project"
  ),
  "menura_50_sort" AS (
    SELECT
      "deptno",
      "job",
      "n"
    FROM "menura_49_concatenate"
    ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST
  )
SELECT
  "deptno",
  "job",
  "n"
FROM "menura_50_sort"
ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST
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