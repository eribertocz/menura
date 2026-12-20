WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO",
      "loc" AS "D.LOC"
    FROM "hr"."dept"
  ),
  "menura_3_join" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON "DEPTNO" = "D.DEPTNO"
  ),
  "menura_4_aggregate" AS (
    SELECT
      "D.LOC" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_3_join"
    GROUP BY 1
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "loc",
      "metric_1_component_1" AS "n"
    FROM "menura_4_aggregate"
  ),
  "menura_6_sort" AS (
    SELECT
      "loc",
      "n"
    FROM "menura_5_project"
    ORDER BY "loc" ASC NULLS LAST
  )
SELECT
  "loc",
  "n"
FROM "menura_6_sort"
ORDER BY "loc" ASC NULLS LAST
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