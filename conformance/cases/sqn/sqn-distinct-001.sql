WITH
  "menura_1_scan" AS (
    SELECT
      "comm" AS "COMM",
      "deptno" AS "DEPTNO",
      "mgr" AS "MGR"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "COMM",
      "DEPTNO",
      "MGR"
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
      "COMM",
      "DEPTNO",
      "MGR"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" IN (CAST($1 AS BIGINT), CAST($2 AS BIGINT))
  ),
  "menura_10_project" AS (
    SELECT
      "COMM" AS "dimension_1",
      "MGR" AS "dimension_2"
    FROM "menura_9_filter"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "comm",
      "dimension_2" AS "mgr"
    FROM "menura_10_project"
  ),
  "menura_12_distinct" AS (
    SELECT
      "comm",
      "mgr"
    FROM "menura_11_project"
    GROUP BY "comm", "mgr"
  ),
  "menura_13_sort" AS (
    SELECT
      "comm",
      "mgr"
    FROM "menura_12_distinct"
    ORDER BY "comm" ASC NULLS LAST, "mgr" ASC NULLS LAST
  )
SELECT
  "comm",
  "mgr"
FROM "menura_13_sort"
ORDER BY "comm" ASC NULLS LAST, "mgr" ASC NULLS LAST