WITH
  "menura_1_scan" AS (
    SELECT
      "empno" AS "EMPNO",
      "species" AS "SPECIES",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."pet"
  ),
  "menura_2_scan" AS (
    SELECT
      "empno" AS "EMPNO"
    FROM "hr"."emp"
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO"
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
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."EMPNO" AS "EMPNO"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_related" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_2_scan"
    GROUP BY 1
  ),
  "menura_12_visible" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_semijoin"
    GROUP BY 1
  ),
  "menura_13_semijoin" AS (
    SELECT
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."SPECIES" AS "SPECIES",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_1_scan" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."EMPNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."EMPNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_scan" AS (
    SELECT
      "deptno" AS "E.DEPTNO",
      "empno" AS "E.EMPNO",
      ROW_NUMBER() OVER () AS "E.menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_15_filter" AS (
    SELECT
      "E.DEPTNO",
      "E.EMPNO",
      "E.menura.row_identity"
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
      "menura_row"."E.DEPTNO" AS "E.DEPTNO",
      "menura_row"."E.EMPNO" AS "E.EMPNO",
      "menura_row"."E.menura.row_identity" AS "E.menura.row_identity"
    FROM "menura_15_filter" AS "menura_row"
    JOIN "menura_19_related" AS "menura_related" ON "menura_row"."E.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_20_visible" AS "menura_visible" ON "menura_row"."E.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_22_join" AS (
    SELECT
      "EMPNO",
      "SPECIES",
      "menura.row_identity",
      "E.DEPTNO",
      "E.EMPNO",
      "E.menura.row_identity"
    FROM "menura_13_semijoin"
    FULL JOIN "menura_21_semijoin" ON "EMPNO" = "E.EMPNO"
  ),
  "menura_23_deduplicate" AS (
    SELECT
      "EMPNO",
      "SPECIES",
      "menura.row_identity",
      "E.DEPTNO",
      "E.EMPNO",
      "E.menura.row_identity"
    FROM "menura_22_join"
    WHERE "menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "SPECIES", "menura.row_identity") = 1
  ),
  "menura_24_aggregate" AS (
    SELECT
      "SPECIES" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_23_deduplicate"
    GROUP BY 1
  ),
  "menura_25_deduplicate" AS (
    SELECT
      "EMPNO",
      "SPECIES",
      "menura.row_identity",
      "E.DEPTNO",
      "E.EMPNO",
      "E.menura.row_identity"
    FROM "menura_22_join"
    WHERE "E.menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "SPECIES", "E.menura.row_identity") = 1
  ),
  "menura_26_aggregate" AS (
    SELECT
      "SPECIES" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_25_deduplicate"
    GROUP BY 1
  ),
  "menura_27_aggregate" AS (
    SELECT
      "SPECIES" AS "dimension_1"
    FROM "menura_22_join"
    GROUP BY 1
  ),
  "menura_28_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_24_aggregate"
  ),
  "menura_29_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_26_aggregate"
  ),
  "menura_30_present" AS (
    SELECT
      "dimension_1",
      TRUE AS "menura.present"
    FROM "menura_27_aggregate"
  ),
  "menura_31_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_24_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_26_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_27_aggregate"
  ),
  "menura_32_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_2_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_2_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_1_component_1"
    FROM "menura_31_keys" AS "menura_keys"
    LEFT JOIN "menura_28_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_29_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
    LEFT JOIN "menura_30_present" AS "menura_branch_3" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_3"."dimension_1")
  ),
  "menura_33_project" AS (
    SELECT
      "dimension_1" AS "species",
      "metric_1_component_1" AS "owners",
      "metric_2_component_1" AS "pets"
    FROM "menura_32_stitch"
  ),
  "menura_34_sort" AS (
    SELECT
      "species",
      "owners",
      "pets"
    FROM "menura_33_project"
    ORDER BY "species" ASC NULLS FIRST
  )
SELECT
  "species",
  "owners",
  "pets"
FROM "menura_34_sort"
ORDER BY "species" ASC NULLS FIRST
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