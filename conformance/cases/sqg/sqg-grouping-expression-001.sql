WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO"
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
      COUNT(*) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_8_semijoin"
    GROUP BY 1
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "n"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "deptno" AS "deptno",
      CAST(CASE WHEN (CAST($1 AS BIGINT) = CAST($2 AS BIGINT)) THEN CAST($3 AS VARCHAR) ELSE CAST($4 AS VARCHAR) END AS VARCHAR) AS "level",
      "n" AS "n"
    FROM "menura_10_project"
  ),
  "menura_12_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_13_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_12_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_14_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_16_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_15_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_17_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_14_scan"
    GROUP BY 1
  ),
  "menura_18_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_16_filter"
    GROUP BY 1
  ),
  "menura_19_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_13_filter" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_aggregate" AS (
    SELECT
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_19_semijoin"
  ),
  "menura_21_project" AS (
    SELECT
      "metric_1_component_1" AS "n"
    FROM "menura_20_aggregate"
  ),
  "menura_22_project" AS (
    SELECT
      CAST(NULL AS INTEGER) AS "deptno",
      CAST(CASE WHEN (CAST($5 AS BIGINT) = CAST($2 AS BIGINT)) THEN CAST($3 AS VARCHAR) ELSE CAST($4 AS VARCHAR) END AS VARCHAR) AS "level",
      "n" AS "n"
    FROM "menura_21_project"
  ),
  "menura_23_concatenate" AS (
    SELECT
      "deptno",
      "level",
      "n"
    FROM "menura_11_project"
    UNION ALL
    SELECT
      "deptno",
      "level",
      "n"
    FROM "menura_22_project"
  ),
  "menura_24_sort" AS (
    SELECT
      "deptno",
      "level",
      "n"
    FROM "menura_23_concatenate"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "level",
  "n"
FROM "menura_24_sort"
ORDER BY "deptno" ASC NULLS LAST