WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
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
      "menura_row"."menura.row_identity"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      ROW_NUMBER() OVER () AS "D.menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_10_filter" AS (
    SELECT
      "D.menura.row_identity"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_join" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "D.menura.row_identity"
    FROM "menura_8_semijoin"
    FULL JOIN "menura_10_filter" ON CAST($1 AS BOOLEAN)
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "D.menura.row_identity"
    FROM "menura_11_join"
    WHERE "menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_12_deduplicate"
  ),
  "menura_14_deduplicate" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "D.menura.row_identity"
    FROM "menura_11_join"
    WHERE "D.menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "D.menura.row_identity") = 1
  ),
  "menura_15_aggregate" AS (
    SELECT
      CAST(COUNT(*) AS BIGINT) AS "metric_2_component_1"
    FROM "menura_14_deduplicate"
  ),
  "menura_16_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_17_present" AS (
    SELECT
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_15_aggregate"
  ),
  "menura_18_stitch" AS (
    SELECT
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE CAST(0 AS BIGINT) END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE CAST(0 AS BIGINT) END AS "metric_2_component_1"
    FROM "menura_16_present" AS "menura_branch_1"
    LEFT JOIN "menura_17_present" AS "menura_branch_2" ON TRUE
  ),
  "menura_19_project" AS (
    SELECT
      "metric_1_component_1" AS "employees",
      "metric_2_component_1" AS "departments"
    FROM "menura_18_stitch"
  )
SELECT
  "employees",
  "departments"
FROM "menura_19_project"