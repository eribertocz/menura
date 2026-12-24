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
      "menura_row".*
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_10_filter" AS (
    SELECT
      "D.DEPTNO"
    FROM "menura_9_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_11_join" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "D.DEPTNO"
    FROM "menura_8_semijoin"
    FULL JOIN "menura_10_filter" ON "DEPTNO" = "D.DEPTNO"
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "DEPTNO",
      "D.DEPTNO"
    FROM "menura_11_join"
    WHERE "menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "D.DEPTNO", "menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "D.DEPTNO" AS "dimension_2",
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_12_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_14_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "D.DEPTNO" AS "dimension_2"
    FROM "menura_11_join"
    GROUP BY 1, 2
  ),
  "menura_15_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_16_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      TRUE AS "menura.present"
    FROM "menura_14_aggregate"
  ),
  "menura_17_keys" AS (
    SELECT
      "dimension_1",
      "dimension_2"
    FROM "menura_13_aggregate"
    UNION
    SELECT
      "dimension_1",
      "dimension_2"
    FROM "menura_14_aggregate"
  ),
  "menura_18_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      "menura_keys"."dimension_2" AS "dimension_2",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE CAST(0 AS BIGINT) END AS "metric_1_component_1"
    FROM "menura_17_keys" AS "menura_keys"
    LEFT JOIN "menura_15_present" AS "menura_branch_1" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_1"."dimension_1" AND "menura_keys"."dimension_2" IS NOT DISTINCT FROM "menura_branch_1"."dimension_2"
    LEFT JOIN "menura_16_present" AS "menura_branch_2" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_2"."dimension_1" AND "menura_keys"."dimension_2" IS NOT DISTINCT FROM "menura_branch_2"."dimension_2"
  ),
  "menura_19_project" AS (
    SELECT
      "dimension_1" AS "emp_deptno",
      "dimension_2" AS "dept_deptno",
      "metric_1_component_1" AS "employees"
    FROM "menura_18_stitch"
  ),
  "menura_20_sort" AS (
    SELECT
      "emp_deptno",
      "dept_deptno",
      "employees"
    FROM "menura_19_project"
    ORDER BY "dept_deptno" ASC NULLS LAST
  )
SELECT
  "emp_deptno",
  "dept_deptno",
  "employees"
FROM "menura_20_sort"
ORDER BY "dept_deptno" ASC NULLS LAST