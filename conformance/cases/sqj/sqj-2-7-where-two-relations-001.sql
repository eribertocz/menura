WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity"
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
      "menura_row"."DEPTNO",
      "menura_row"."JOB",
      "menura_row"."menura.row_identity"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO",
      "loc" AS "D.LOC"
    FROM "hr"."dept"
  ),
  "menura_10_filter" AS (
    SELECT
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_join" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity",
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_8_semijoin"
    INNER JOIN "menura_10_filter" ON "DEPTNO" = "D.DEPTNO"
  ),
  "menura_12_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity",
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_11_join"
    WHERE ("JOB" = CAST($1 AS VARCHAR)) OR ("D.LOC" = CAST($2 AS VARCHAR))
  ),
  "menura_13_deduplicate" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "menura.row_identity",
      "D.DEPTNO",
      "D.LOC"
    FROM "menura_12_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "D.LOC", "menura.row_identity") = 1
  ),
  "menura_14_aggregate" AS (
    SELECT
      "D.LOC" AS "dimension_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_13_deduplicate"
    GROUP BY 1
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "loc",
      "metric_1_component_1" AS "n"
    FROM "menura_14_aggregate"
  ),
  "menura_16_sort" AS (
    SELECT
      "loc",
      "n"
    FROM "menura_15_project"
    ORDER BY "loc" ASC NULLS LAST
  )
SELECT
  "loc",
  "n"
FROM "menura_16_sort"
ORDER BY "loc" ASC NULLS LAST