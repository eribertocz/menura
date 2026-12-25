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
  "menura_9_project" AS (
    SELECT
      "DEPTNO" AS "DEPTNO",
      "JOB" AS "JOB",
      "SAL" AS "SAL",
      "JOB" AS "menura.dimension_2"
    FROM "menura_8_semijoin"
  ),
  "menura_10_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      "menura.dimension_2" AS "dimension_2",
      CAST(SUM("SAL") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_9_project"
    GROUP BY 1, 2
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "job",
      "metric_1_component_1" AS "payroll",
      "dimension_2" AS "menura.having_key_3"
    FROM "menura_10_aggregate"
  ),
  "menura_12_filter" AS (
    SELECT
      "job",
      "payroll",
      "menura.having_key_3"
    FROM "menura_11_project"
    WHERE "menura.having_key_3" <> CAST($1 AS VARCHAR)
  ),
  "menura_13_sort" AS (
    SELECT
      "job",
      "payroll",
      "menura.having_key_3"
    FROM "menura_12_filter"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job",
  "payroll"
FROM "menura_13_sort"
ORDER BY "job" ASC NULLS LAST