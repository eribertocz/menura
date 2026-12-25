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
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_10_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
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
      "menura_row"."JOB" AS "JOB"
    FROM "menura_10_filter" AS "menura_row"
    JOIN "menura_14_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_15_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_17_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_16_semijoin"
    WHERE "JOB" = {p1:String}
  ),
  "menura_18_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1"
    FROM "menura_17_filter"
  ),
  "menura_19_project" AS (
    SELECT
      "dimension_1" AS "deptno"
    FROM "menura_18_project"
  ),
  "menura_20_project" AS (
    SELECT
      "deptno" AS "T.DEPTNO"
    FROM "menura_19_project"
  ),
  "menura_21_join" AS (
    SELECT
      "JOB",
      "SAL",
      "menura.row_identity"
    FROM "menura_8_semijoin"
    INNER JOIN "menura_20_project" ON "DEPTNO" = "T.DEPTNO"
  ),
  "menura_22_deduplicate" AS (
    SELECT
      "JOB",
      "SAL"
    FROM "menura_21_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "JOB", "menura.row_identity") = 1
  ),
  "menura_23_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_22_deduplicate"
    GROUP BY 1
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "job",
      "metric_1_component_1" AS "sum_sal"
    FROM "menura_23_aggregate"
  ),
  "menura_25_sort" AS (
    SELECT
      "job",
      "sum_sal"
    FROM "menura_24_project"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job",
  "sum_sal"
FROM "menura_25_sort"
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