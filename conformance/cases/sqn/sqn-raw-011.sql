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
  "menura_9_project" AS (
    SELECT
      "DEPTNO" AS "DEPTNO",
      CAST(CAST($1 AS BOOLEAN) AS BOOLEAN) AS "menura.dimension_1"
    FROM "menura_8_semijoin"
  ),
  "menura_10_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_9_project"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "menura.row"
    FROM "menura_10_project"
  ),
  "menura_12_aggregate" AS (
    SELECT
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_12_aggregate"
  ),
  "menura_14_project" AS (
    SELECT
      "metric_1_component_1" AS "staff"
    FROM "menura_13_project"
  )
SELECT
  "staff"
FROM "menura_14_project"