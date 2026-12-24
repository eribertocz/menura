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
  "menura_9_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO",
      ROW_NUMBER() OVER () AS "D.menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_10_filter" AS (
    SELECT
      "D.DEPTNO",
      "D.menura.row_identity"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_join" AS (
    SELECT
      "JOB",
      "D.menura.row_identity"
    FROM "menura_8_semijoin"
    INNER JOIN "menura_10_filter" ON "DEPTNO" = "D.DEPTNO"
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "JOB"
    FROM "menura_11_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "JOB", "D.menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_12_deduplicate"
    GROUP BY 1
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "job",
      "metric_1_component_1" AS "dept_count",
      "metric_2_component_1" AS "menura.having_3"
    FROM "menura_13_aggregate"
  ),
  "menura_15_filter" AS (
    SELECT
      "job",
      "dept_count",
      "menura.having_3"
    FROM "menura_14_project"
    WHERE "menura.having_3" > {p1:Int64}
  ),
  "menura_16_sort" AS (
    SELECT
      "job",
      "dept_count",
      "menura.having_3"
    FROM "menura_15_filter"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job",
  "dept_count"
FROM "menura_16_sort"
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