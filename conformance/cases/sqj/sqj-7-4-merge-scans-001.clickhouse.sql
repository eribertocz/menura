WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "sal" AS "SAL",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO",
      "head" AS "D.HEAD",
      "loc" AS "D.LOC",
      ROW_NUMBER() OVER () AS "D.menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_3_join" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "SAL",
      "menura.row_identity",
      "D.DEPTNO",
      "D.HEAD",
      "D.LOC",
      "D.menura.row_identity"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON ("DEPTNO" = "D.DEPTNO") AND ("D.HEAD" = "EMPNO")
  ),
  "menura_4_aggregate" AS (
    SELECT
      "D.LOC" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_3_join"
    GROUP BY 1
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "loc",
      "metric_1_component_1" AS "sal",
      "metric_2_component_1" AS "departments"
    FROM "menura_4_aggregate"
  ),
  "menura_6_sort" AS (
    SELECT
      "loc",
      "sal",
      "departments"
    FROM "menura_5_project"
    ORDER BY "loc" ASC NULLS LAST
  )
SELECT
  "loc",
  "sal",
  "departments"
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