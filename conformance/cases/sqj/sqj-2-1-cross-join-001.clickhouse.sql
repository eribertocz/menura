WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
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
      "menura_row"."SAL" AS "SAL",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "grade" AS "G.GRADE",
      "hisal" AS "G.HISAL",
      "losal" AS "G.LOSAL",
      ROW_NUMBER() OVER () AS "G.menura.row_identity"
    FROM "hr"."salgrade"
  ),
  "menura_10_join" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "menura.row_identity",
      "G.GRADE",
      "G.HISAL",
      "G.LOSAL",
      "G.menura.row_identity"
    FROM "menura_8_semijoin"
    CROSS JOIN "menura_9_scan"
  ),
  "menura_11_filter" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "menura.row_identity",
      "G.GRADE",
      "G.HISAL",
      "G.LOSAL",
      "G.menura.row_identity"
    FROM "menura_10_join"
    WHERE "SAL" BETWEEN "G.LOSAL" AND "G.HISAL"
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "menura.row_identity",
      "G.GRADE",
      "G.HISAL",
      "G.LOSAL",
      "G.menura.row_identity"
    FROM "menura_11_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "G.GRADE", "menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      "G.GRADE" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_12_deduplicate"
    GROUP BY 1
  ),
  "menura_14_deduplicate" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "menura.row_identity",
      "G.GRADE",
      "G.HISAL",
      "G.LOSAL",
      "G.menura.row_identity"
    FROM "menura_11_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "G.GRADE", "G.menura.row_identity") = 1
  ),
  "menura_15_aggregate" AS (
    SELECT
      "G.GRADE" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_14_deduplicate"
    GROUP BY 1
  ),
  "menura_16_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_17_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_15_aggregate"
  ),
  "menura_18_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_13_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_15_aggregate"
  ),
  "menura_19_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_2_component_1"
    FROM "menura_18_keys" AS "menura_keys"
    LEFT JOIN "menura_16_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_17_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_20_project" AS (
    SELECT
      "dimension_1" AS "grade",
      "metric_1_component_1" AS "n",
      "metric_2_component_1" AS "grades"
    FROM "menura_19_stitch"
  ),
  "menura_21_sort" AS (
    SELECT
      "grade",
      "n",
      "grades"
    FROM "menura_20_project"
    ORDER BY "grade" ASC NULLS LAST
  )
SELECT
  "grade",
  "n",
  "grades"
FROM "menura_21_sort"
ORDER BY "grade" ASC NULLS LAST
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