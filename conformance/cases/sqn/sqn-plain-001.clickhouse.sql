WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "dname" AS "DNAME"
    FROM "hr"."dept"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "DNAME"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "E.DEPTNO",
      "ename" AS "E.ENAME",
      "job" AS "E.JOB",
      "sal" AS "E.SAL"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "E.DEPTNO",
      "E.ENAME",
      "E.JOB",
      "E.SAL"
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
      "menura_row"."E.DEPTNO" AS "E.DEPTNO",
      "menura_row"."E.ENAME" AS "E.ENAME",
      "menura_row"."E.JOB" AS "E.JOB",
      "menura_row"."E.SAL" AS "E.SAL"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."E.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."E.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_join" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "E.DEPTNO",
      "E.ENAME",
      "E.JOB",
      "E.SAL"
    FROM "menura_2_filter"
    INNER JOIN "menura_10_semijoin" ON "DEPTNO" = "E.DEPTNO"
  ),
  "menura_12_filter" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "E.DEPTNO",
      "E.ENAME",
      "E.JOB",
      "E.SAL"
    FROM "menura_11_join"
    WHERE "E.JOB" = {p1:String}
  ),
  "menura_13_project" AS (
    SELECT
      "DNAME" AS "dimension_1",
      "E.ENAME" AS "dimension_2",
      "E.SAL" AS "dimension_3"
    FROM "menura_12_filter"
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "dname",
      "dimension_2" AS "ename",
      "dimension_3" AS "sal"
    FROM "menura_13_project"
  ),
  "menura_15_sort" AS (
    SELECT
      "dname",
      "ename",
      "sal"
    FROM "menura_14_project"
    ORDER BY "dname" ASC NULLS LAST, "ename" ASC NULLS LAST
  )
SELECT
  "dname",
  "ename",
  "sal"
FROM "menura_15_sort"
ORDER BY "dname" ASC NULLS LAST, "ename" ASC NULLS LAST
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