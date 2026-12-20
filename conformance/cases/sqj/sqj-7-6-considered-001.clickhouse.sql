WITH
  "menura_1_scan" AS (
    SELECT
      "comm" AS "COMM",
      "ename" AS "ENAME",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."bonus"
  ),
  "menura_2_scan" AS (
    SELECT
      "ename" AS "E.ENAME",
      "job" AS "E.JOB"
    FROM "hr"."emp"
  ),
  "menura_3_join" AS (
    SELECT
      "COMM",
      "ENAME",
      "menura.row_identity",
      "E.ENAME",
      "E.JOB"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "ENAME" = "E.ENAME"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "COMM",
      "ENAME",
      "menura.row_identity",
      "E.ENAME",
      "E.JOB"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "E.JOB", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "E.JOB" AS "dimension_1",
      CAST(sumOrNull("COMM") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "job",
      "metric_1_component_1" AS "bonus"
    FROM "menura_5_aggregate"
  ),
  "menura_7_sort" AS (
    SELECT
      "job",
      "bonus"
    FROM "menura_6_project"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job",
  "bonus"
FROM "menura_7_sort"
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