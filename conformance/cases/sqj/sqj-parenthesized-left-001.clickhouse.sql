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
      "deptno" AS "E.DEPTNO",
      "empno" AS "E.EMPNO"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "E.DEPTNO",
      "E.EMPNO"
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
      "menura_row"."E.DEPTNO" AS "E.DEPTNO",
      "menura_row"."E.EMPNO" AS "E.EMPNO"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."E.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."E.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_scan" AS (
    SELECT
      "empno" AS "P.EMPNO",
      ROW_NUMBER() OVER () AS "P.menura.row_identity"
    FROM "hr"."pet"
  ),
  "menura_12_scan" AS (
    SELECT
      "empno" AS "EMPNO"
    FROM "hr"."emp"
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_14_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME"
    FROM "menura_13_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_16_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_15_scan"
    GROUP BY 1
  ),
  "menura_17_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_7_filter"
    GROUP BY 1
  ),
  "menura_18_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."ENAME" AS "ENAME"
    FROM "menura_14_filter" AS "menura_row"
    JOIN "menura_16_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_17_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_19_related" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_12_scan"
    GROUP BY 1
  ),
  "menura_20_visible" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_18_semijoin"
    GROUP BY 1
  ),
  "menura_21_semijoin" AS (
    SELECT
      "menura_row"."P.EMPNO" AS "P.EMPNO",
      "menura_row"."P.menura.row_identity" AS "P.menura.row_identity"
    FROM "menura_11_scan" AS "menura_row"
    JOIN "menura_19_related" AS "menura_related" ON "menura_row"."P.EMPNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_20_visible" AS "menura_visible" ON "menura_row"."P.EMPNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_22_join" AS (
    SELECT
      "E.DEPTNO",
      "P.menura.row_identity"
    FROM "menura_10_semijoin"
    INNER JOIN "menura_21_semijoin" ON "P.EMPNO" = "E.EMPNO"
  ),
  "menura_23_join" AS (
    SELECT
      "DNAME",
      "menura.row_identity",
      "P.menura.row_identity"
    FROM "menura_2_filter"
    LEFT JOIN "menura_22_join" ON "E.DEPTNO" = "DEPTNO"
  ),
  "menura_24_deduplicate" AS (
    SELECT
      "DNAME"
    FROM "menura_23_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DNAME", "menura.row_identity") = 1
  ),
  "menura_25_aggregate" AS (
    SELECT
      "DNAME" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_24_deduplicate"
    GROUP BY 1
  ),
  "menura_26_deduplicate" AS (
    SELECT
      "DNAME"
    FROM "menura_23_join"
    WHERE "P.menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DNAME", "P.menura.row_identity") = 1
  ),
  "menura_27_aggregate" AS (
    SELECT
      "DNAME" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_26_deduplicate"
    GROUP BY 1
  ),
  "menura_28_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_25_aggregate"
  ),
  "menura_29_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_27_aggregate"
  ),
  "menura_30_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_25_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_27_aggregate"
  ),
  "menura_31_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_2_component_1"
    FROM "menura_30_keys" AS "menura_keys"
    LEFT JOIN "menura_28_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_29_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_32_project" AS (
    SELECT
      "dimension_1" AS "dname",
      "metric_1_component_1" AS "departments",
      "metric_2_component_1" AS "pets"
    FROM "menura_31_stitch"
  ),
  "menura_33_sort" AS (
    SELECT
      "dname",
      "departments",
      "pets"
    FROM "menura_32_project"
    ORDER BY "dname" ASC NULLS LAST
  )
SELECT
  "dname",
  "departments",
  "pets"
FROM "menura_33_sort"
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