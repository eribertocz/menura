WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "ename" AS "ENAME",
      "job" AS "JOB",
      "sal" AS "SAL",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "ENAME",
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
      "menura_row"."ENAME" AS "ENAME",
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
      "comm" AS "B.COMM",
      "ename" AS "B.ENAME",
      "job" AS "B.JOB",
      ROW_NUMBER() OVER () AS "B.menura.row_identity"
    FROM "hr"."bonus"
  ),
  "menura_10_scan" AS (
    SELECT
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_11_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_12_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME"
    FROM "menura_11_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_14_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_13_scan"
    GROUP BY 1
  ),
  "menura_15_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_16_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."ENAME" AS "ENAME"
    FROM "menura_12_filter" AS "menura_row"
    JOIN "menura_14_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_15_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_17_related" AS (
    SELECT
      "ENAME" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_scan"
    GROUP BY 1
  ),
  "menura_18_visible" AS (
    SELECT
      "ENAME" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_semijoin"
    GROUP BY 1
  ),
  "menura_19_semijoin" AS (
    SELECT
      "menura_row"."B.COMM" AS "B.COMM",
      "menura_row"."B.ENAME" AS "B.ENAME",
      "menura_row"."B.JOB" AS "B.JOB",
      "menura_row"."B.menura.row_identity" AS "B.menura.row_identity"
    FROM "menura_9_scan" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."B.ENAME" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."B.ENAME" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_join" AS (
    SELECT
      "SAL",
      "menura.row_identity",
      "B.COMM",
      "B.ENAME",
      "B.menura.row_identity"
    FROM "menura_8_semijoin"
    INNER JOIN "menura_19_semijoin" ON ("ENAME" = "B.ENAME") AND ("JOB" = "B.JOB")
  ),
  "menura_21_deduplicate" AS (
    SELECT
      "SAL",
      "B.ENAME"
    FROM "menura_20_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "B.ENAME", "menura.row_identity") = 1
  ),
  "menura_22_aggregate" AS (
    SELECT
      "B.ENAME" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_21_deduplicate"
    GROUP BY 1
  ),
  "menura_23_deduplicate" AS (
    SELECT
      "B.COMM",
      "B.ENAME"
    FROM "menura_20_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "B.ENAME", "B.menura.row_identity") = 1
  ),
  "menura_24_aggregate" AS (
    SELECT
      "B.ENAME" AS "dimension_1",
      CAST(sumOrNull("B.COMM") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_23_deduplicate"
    GROUP BY 1
  ),
  "menura_25_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_22_aggregate"
  ),
  "menura_26_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_24_aggregate"
  ),
  "menura_27_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_22_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_24_aggregate"
  ),
  "menura_28_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1"
    FROM "menura_27_keys" AS "menura_keys"
    LEFT JOIN "menura_25_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_26_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "ename",
      "metric_1_component_1" AS "bonus",
      "metric_2_component_1" AS "sal"
    FROM "menura_28_stitch"
  ),
  "menura_30_sort" AS (
    SELECT
      "ename",
      "bonus",
      "sal"
    FROM "menura_29_project"
    ORDER BY "ename" ASC NULLS LAST
  )
SELECT
  "ename",
  "bonus",
  "sal"
FROM "menura_30_sort"
ORDER BY "ename" ASC NULLS LAST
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