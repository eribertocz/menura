WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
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
  "menura_9_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(SUM("SAL") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_8_semijoin"
    GROUP BY 1
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_10_project"
  ),
  "menura_12_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.measure_1" AS "MENURA.MEASURE_1"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "MENURA.KEY_1" AS "MENURA.KEY_1",
      "MENURA.MEASURE_1" AS "MENURA.MEASURE_1",
      CAST(CAST($1 AS VARCHAR) AS VARCHAR) AS "menura.dimension_1"
    FROM "menura_12_project"
  ),
  "menura_14_project" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      "MENURA.KEY_1" AS "dimension_2",
      "MENURA.MEASURE_1" AS "dimension_3"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "label",
      "dimension_2" AS "deptno",
      "dimension_3" AS "amount"
    FROM "menura_14_project"
  ),
  "menura_16_sort" AS (
    SELECT
      "label",
      "deptno",
      "amount"
    FROM "menura_15_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "label",
  "deptno",
  "amount"
FROM "menura_16_sort"
ORDER BY "deptno" ASC NULLS LAST