WITH
  "menura_1_scan" AS (
    SELECT
      "comm" AS "COMM",
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "COMM",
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
      "JOB",
      "SAL"
    FROM "menura_8_semijoin"
    WHERE (NOT ("COMM" IS NULL)) AND ((-"SAL") < (-CAST(CAST($1 AS BIGINT) AS HUGEINT)))
  ),
  "menura_10_aggregate" AS (
    SELECT
      "JOB" AS "dimension_1",
      CAST(SUM("SAL") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_9_filter"
    GROUP BY 1
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "job",
      "metric_1_component_1" AS "payroll"
    FROM "menura_10_aggregate"
  ),
  "menura_12_sort" AS (
    SELECT
      "job",
      "payroll"
    FROM "menura_11_project"
    ORDER BY "job" ASC NULLS LAST
  )
SELECT
  "job",
  "payroll"
FROM "menura_12_sort"
ORDER BY "job" ASC NULLS LAST