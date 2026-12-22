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
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME"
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
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."ENAME" AS "ENAME"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_related" AS (
    SELECT
      "ENAME" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_2_scan"
    GROUP BY 1
  ),
  "menura_12_visible" AS (
    SELECT
      "ENAME" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_semijoin"
    GROUP BY 1
  ),
  "menura_13_semijoin" AS (
    SELECT
      "menura_row"."COMM" AS "COMM",
      "menura_row"."ENAME" AS "ENAME",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_1_scan" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."ENAME" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."ENAME" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_scan" AS (
    SELECT
      "deptno" AS "E.DEPTNO",
      "empno" AS "E.EMPNO",
      "ename" AS "E.ENAME"
    FROM "hr"."emp"
  ),
  "menura_15_filter" AS (
    SELECT
      "E.DEPTNO",
      "E.EMPNO",
      "E.ENAME"
    FROM "menura_14_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_16_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_17_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_scan"
    GROUP BY 1
  ),
  "menura_18_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_7_filter"
    GROUP BY 1
  ),
  "menura_19_semijoin" AS (
    SELECT
      "menura_row"."E.DEPTNO" AS "E.DEPTNO",
      "menura_row"."E.EMPNO" AS "E.EMPNO",
      "menura_row"."E.ENAME" AS "E.ENAME"
    FROM "menura_15_filter" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."E.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."E.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_join" AS (
    SELECT
      "COMM",
      "menura.row_identity",
      "E.EMPNO"
    FROM "menura_13_semijoin"
    INNER JOIN "menura_19_semijoin" ON "ENAME" = "E.ENAME"
  ),
  "menura_21_scan" AS (
    SELECT
      "empno" AS "P.EMPNO",
      "species" AS "P.SPECIES"
    FROM "hr"."pet"
  ),
  "menura_22_scan" AS (
    SELECT
      "empno" AS "EMPNO"
    FROM "hr"."emp"
  ),
  "menura_23_related" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_22_scan"
    GROUP BY 1
  ),
  "menura_24_visible" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_semijoin"
    GROUP BY 1
  ),
  "menura_25_semijoin" AS (
    SELECT
      "menura_row"."P.EMPNO" AS "P.EMPNO",
      "menura_row"."P.SPECIES" AS "P.SPECIES"
    FROM "menura_21_scan" AS "menura_row"
    JOIN "menura_23_related" AS "menura_related" ON "menura_row"."P.EMPNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_24_visible" AS "menura_visible" ON "menura_row"."P.EMPNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_26_join" AS (
    SELECT
      "COMM",
      "menura.row_identity",
      "P.SPECIES"
    FROM "menura_20_join"
    INNER JOIN "menura_25_semijoin" ON "P.EMPNO" = "E.EMPNO"
  ),
  "menura_27_deduplicate" AS (
    SELECT
      "COMM",
      "P.SPECIES"
    FROM "menura_26_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "P.SPECIES", "menura.row_identity") = 1
  ),
  "menura_28_aggregate" AS (
    SELECT
      "P.SPECIES" AS "dimension_1",
      CAST(sumOrNull("COMM") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_27_deduplicate"
    GROUP BY 1
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "species",
      "metric_1_component_1" AS "bonus"
    FROM "menura_28_aggregate"
  ),
  "menura_30_sort" AS (
    SELECT
      "species",
      "bonus"
    FROM "menura_29_project"
    ORDER BY "species" ASC NULLS LAST
  )
SELECT
  "species",
  "bonus"
FROM "menura_30_sort"
ORDER BY "species" ASC NULLS LAST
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