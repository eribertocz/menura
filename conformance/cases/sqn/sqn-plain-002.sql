WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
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
      "JOB"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" IN (CAST($1 AS BIGINT), CAST($2 AS BIGINT))
  ),
  "menura_10_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2"
    FROM "menura_9_filter"
    GROUP BY 1, 2
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "job"
    FROM "menura_10_aggregate"
  ),
  "menura_12_sort" AS (
    SELECT
      "deptno",
      "job"
    FROM "menura_11_project"
    ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST
  )
SELECT
  "deptno",
  "job"
FROM "menura_12_sort"
ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST