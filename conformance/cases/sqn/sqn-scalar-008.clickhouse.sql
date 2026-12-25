WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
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
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_10_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_12_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_13_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_12_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_14_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_11_scan"
    GROUP BY 1
  ),
  "menura_15_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_13_filter"
    GROUP BY 1
  ),
  "menura_16_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_10_filter" AS "menura_row"
    JOIN "menura_14_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_15_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_17_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2",
      CAST(CASE WHEN coalesce(count("SAL"), 0) = 0 THEN NULL ELSE toFloat64(sum("SAL")) / toFloat64(count("SAL")) END AS Nullable(Float64)) AS "metric_1_component_1"
    FROM "menura_16_semijoin"
    GROUP BY 1, 2
  ),
  "menura_18_project" AS (
    SELECT
      "dimension_1" AS "MENURA_KEY_1",
      "dimension_2" AS "MENURA_KEY_2",
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_17_aggregate"
  ),
  "menura_19_project" AS (
    SELECT
      "MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      "MENURA_KEY_2" AS "$1.MENURA_KEY_2",
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_18_project"
  ),
  "menura_20_join" AS (
    SELECT
      "DEPTNO",
      "SAL",
      "menura.row_identity",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_8_semijoin"
    LEFT JOIN "menura_19_project" ON ("$1.MENURA_KEY_1" = "DEPTNO") AND ("$1.MENURA_KEY_2" = "JOB")
  ),
  "menura_21_filter" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity"
    FROM "menura_20_join"
    WHERE CASE WHEN toFloat64("SAL") IS NULL OR "$1.MENURA_SUBQUERY_VALUE" IS NULL THEN NULL ELSE (isNaN(toFloat64("SAL")), if(isNaN(toFloat64("SAL")), 0, toFloat64("SAL"))) > (isNaN("$1.MENURA_SUBQUERY_VALUE"), if(isNaN("$1.MENURA_SUBQUERY_VALUE"), 0, "$1.MENURA_SUBQUERY_VALUE")) END
  ),
  "menura_22_deduplicate" AS (
    SELECT
      "DEPTNO"
    FROM "menura_21_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "menura.row_identity") = 1
  ),
  "menura_23_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_22_deduplicate"
    GROUP BY 1
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "above"
    FROM "menura_23_aggregate"
  ),
  "menura_25_sort" AS (
    SELECT
      "deptno",
      "above"
    FROM "menura_24_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "above"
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