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
      "deptno" AS "C.DEPTNO",
      ROW_NUMBER() OVER () AS "C.menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_10_filter" AS (
    SELECT
      "C.DEPTNO",
      "C.menura.row_identity"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_12_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_11_scan"
    GROUP BY 1
  ),
  "menura_13_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_14_semijoin" AS (
    SELECT
      "menura_row"."C.DEPTNO" AS "C.DEPTNO",
      "menura_row"."C.menura.row_identity" AS "C.menura.row_identity"
    FROM "menura_10_filter" AS "menura_row"
    JOIN "menura_12_related" AS "menura_related" ON "menura_row"."C.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_13_visible" AS "menura_visible" ON "menura_row"."C.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_15_join" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "menura.row_identity",
      "C.menura.row_identity"
    FROM "menura_8_semijoin"
    INNER JOIN "menura_14_semijoin" ON "DEPTNO" = "C.DEPTNO"
  ),
  "menura_16_deduplicate" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_15_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "menura.row_identity") = 1
  ),
  "menura_17_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_16_deduplicate"
    GROUP BY 1
  ),
  "menura_18_deduplicate" AS (
    SELECT
      "DEPTNO"
    FROM "menura_15_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "C.menura.row_identity") = 1
  ),
  "menura_19_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_18_deduplicate"
    GROUP BY 1
  ),
  "menura_20_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_17_aggregate"
  ),
  "menura_21_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_19_aggregate"
  ),
  "menura_22_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_17_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_19_aggregate"
  ),
  "menura_23_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_2_component_1"
    FROM "menura_22_keys" AS "menura_keys"
    LEFT JOIN "menura_20_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_21_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "sal",
      "metric_2_component_1" AS "colleagues"
    FROM "menura_23_stitch"
  ),
  "menura_25_sort" AS (
    SELECT
      "deptno",
      "sal",
      "colleagues"
    FROM "menura_24_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "sal",
  "colleagues"
FROM "menura_25_sort"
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