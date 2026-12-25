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
  "menura_9_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_8_semijoin"
    WHERE "SAL" > CAST($1 AS BIGINT)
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
      "metric_1_component_1" AS "sal",
      "metric_2_component_1" AS "n"
    FROM "menura_10_aggregate"
  ),
  "menura_12_project" AS (
    SELECT
      "deptno" AS "deptno",
      "sal" AS "sal",
      "n" AS "n"
    FROM "menura_11_project"
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_14_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_13_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_16_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_17_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_16_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_18_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_15_scan"
    GROUP BY 1
  ),
  "menura_19_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_17_filter"
    GROUP BY 1
  ),
  "menura_20_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_14_filter" AS "menura_row"
    JOIN "menura_18_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_19_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_21_filter" AS (
    SELECT
      "SAL"
    FROM "menura_20_semijoin"
    WHERE "SAL" > CAST($1 AS BIGINT)
  ),
  "menura_22_aggregate" AS (
    SELECT
      CAST(SUM("SAL") AS DECIMAL(38,2)) AS "metric_1_component_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_2_component_1"
    FROM "menura_21_filter"
  ),
  "menura_23_project" AS (
    SELECT
      "metric_1_component_1" AS "sal",
      "metric_2_component_1" AS "n"
    FROM "menura_22_aggregate"
  ),
  "menura_24_project" AS (
    SELECT
      CAST(NULL AS INTEGER) AS "deptno",
      "sal" AS "sal",
      "n" AS "n"
    FROM "menura_23_project"
  ),
  "menura_25_concatenate" AS (
    SELECT
      "deptno",
      "sal",
      "n"
    FROM "menura_12_project"
    UNION ALL
    SELECT
      "deptno",
      "sal",
      "n"
    FROM "menura_24_project"
  )
SELECT
  "deptno",
  "sal",
  "n"
FROM "menura_25_concatenate"