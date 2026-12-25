WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "mgr" AS "MGR"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "MGR"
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
      "menura_row"."MGR" AS "MGR"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_project" AS (
    SELECT
      "MGR" AS "dimension_1"
    FROM "menura_8_semijoin"
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "mgr"
    FROM "menura_9_project"
  ),
  "menura_11_project" AS (
    SELECT
      "mgr" AS "mgr"
    FROM "menura_10_project"
  ),
  "menura_12_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "mgr" AS "MGR"
    FROM "hr"."emp"
  ),
  "menura_13_filter" AS (
    SELECT
      "DEPTNO",
      "MGR"
    FROM "menura_12_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_14_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_16_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_15_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_17_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_14_scan"
    GROUP BY 1
  ),
  "menura_18_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_filter"
    GROUP BY 1
  ),
  "menura_19_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."MGR" AS "MGR"
    FROM "menura_13_filter" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_filter" AS (
    SELECT
      "DEPTNO",
      "MGR"
    FROM "menura_19_semijoin"
    WHERE "DEPTNO" = {p1:Int64} OR "DEPTNO" = {p2:Int64}
  ),
  "menura_21_project" AS (
    SELECT
      "MGR" AS "dimension_1"
    FROM "menura_20_filter"
  ),
  "menura_22_project" AS (
    SELECT
      "dimension_1" AS "mgr"
    FROM "menura_21_project"
  ),
  "menura_23_project" AS (
    SELECT
      "mgr" AS "mgr"
    FROM "menura_22_project"
  ),
  "menura_24_setoperation" AS (
    SELECT
      "mgr"
    FROM "menura_11_project"
    INTERSECT ALL
    SELECT
      "mgr"
    FROM "menura_23_project"
  ),
  "menura_25_project" AS (
    SELECT
      "mgr" AS "MGR"
    FROM "menura_24_setoperation"
  ),
  "menura_26_project" AS (
    SELECT
      "MGR" AS "MGR",
      "MGR" AS "menura.dimension_1"
    FROM "menura_25_project"
  ),
  "menura_27_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_26_project"
  ),
  "menura_28_project" AS (
    SELECT
      "dimension_1" AS "mgr"
    FROM "menura_27_project"
  ),
  "menura_29_project" AS (
    SELECT
      "mgr" AS "mgr"
    FROM "menura_28_project"
  ),
  "menura_30_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "mgr" AS "MGR"
    FROM "hr"."emp"
  ),
  "menura_31_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "MGR"
    FROM "menura_30_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_32_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_33_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_34_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_33_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_35_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_32_scan"
    GROUP BY 1
  ),
  "menura_36_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_34_filter"
    GROUP BY 1
  ),
  "menura_37_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB",
      "menura_row"."MGR" AS "MGR"
    FROM "menura_31_filter" AS "menura_row"
    JOIN "menura_35_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_36_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_38_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "MGR"
    FROM "menura_37_semijoin"
    WHERE "JOB" = {p3:String}
  ),
  "menura_39_project" AS (
    SELECT
      "MGR" AS "dimension_1"
    FROM "menura_38_filter"
  ),
  "menura_40_project" AS (
    SELECT
      "dimension_1" AS "mgr"
    FROM "menura_39_project"
  ),
  "menura_41_project" AS (
    SELECT
      "mgr" AS "mgr"
    FROM "menura_40_project"
  ),
  "menura_42_setoperation" AS (
    SELECT
      "mgr"
    FROM "menura_29_project"
    EXCEPT ALL
    SELECT
      "mgr"
    FROM "menura_41_project"
  ),
  "menura_43_project" AS (
    SELECT
      "mgr" AS "MGR"
    FROM "menura_42_setoperation"
  ),
  "menura_44_project" AS (
    SELECT
      "MGR" AS "MGR",
      "MGR" AS "menura.dimension_1"
    FROM "menura_43_project"
  ),
  "menura_45_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_44_project"
  ),
  "menura_46_project" AS (
    SELECT
      "dimension_1" AS "mgr"
    FROM "menura_45_project"
  ),
  "menura_47_sort" AS (
    SELECT
      "mgr"
    FROM "menura_46_project"
    ORDER BY "mgr" ASC NULLS LAST
  )
SELECT
  "mgr"
FROM "menura_47_sort"
ORDER BY "mgr" ASC NULLS LAST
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