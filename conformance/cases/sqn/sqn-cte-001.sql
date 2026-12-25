WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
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
  "menura_9_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_8_semijoin"
    WHERE "JOB" IN (CAST($1 AS VARCHAR), CAST($2 AS VARCHAR))
  ),
  "menura_10_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(SUM("SAL") AS DECIMAL(38,2)) AS "metric_1_component_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_2_component_1"
    FROM "menura_9_filter"
    GROUP BY 1
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "payroll",
      "metric_2_component_1" AS "headcount"
    FROM "menura_10_aggregate"
  ),
  "menura_12_sort" AS (
    SELECT
      "deptno",
      "payroll",
      "headcount"
    FROM "menura_11_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "payroll",
  "headcount"
FROM "menura_12_sort"
ORDER BY "deptno" ASC NULLS LAST