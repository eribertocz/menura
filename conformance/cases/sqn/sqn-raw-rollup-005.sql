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
      "DEPTNO" AS "dimension_1"
    FROM "menura_8_semijoin"
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1"
    FROM "menura_9_project"
  ),
  "menura_11_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1"
    FROM "menura_10_project"
  ),
  "menura_12_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_11_project"
    GROUP BY 1
  ),
  "menura_13_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_12_aggregate"
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "menura.key_1" AS "menura.key_1",
      CAST(CAST($1 AS BIGINT) AS BIGINT) AS "menura.key_2",
      "menura.raw_1" AS "menura.raw_1"
    FROM "menura_14_project"
  ),
  "menura_16_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_17_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_16_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_18_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_19_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_18_scan"
    GROUP BY 1
  ),
  "menura_20_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_21_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_17_filter" AS "menura_row"
    JOIN "menura_19_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_20_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_22_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1"
    FROM "menura_21_semijoin"
  ),
  "menura_23_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1"
    FROM "menura_22_project"
  ),
  "menura_24_aggregate" AS (
    SELECT
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_23_project"
  ),
  "menura_25_project" AS (
    SELECT
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_24_aggregate"
  ),
  "menura_26_project" AS (
    SELECT
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_25_project"
  ),
  "menura_27_project" AS (
    SELECT
      CAST(NULL AS INTEGER) AS "menura.key_1",
      CAST(CAST($2 AS BIGINT) AS BIGINT) AS "menura.key_2",
      "menura.raw_1" AS "menura.raw_1"
    FROM "menura_26_project"
  ),
  "menura_28_concatenate" AS (
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.raw_1"
    FROM "menura_15_project"
    UNION ALL
    SELECT
      "menura.key_1",
      "menura.key_2",
      "menura.raw_1"
    FROM "menura_27_project"
  ),
  "menura_29_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1"
    FROM "menura_28_concatenate"
  ),
  "menura_30_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_31_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_30_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_32_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_31_filter"
    GROUP BY 1
  ),
  "menura_33_project" AS (
    SELECT
      "dimension_1" AS "MENURA_KEY_1",
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_32_aggregate"
  ),
  "menura_34_project" AS (
    SELECT
      "MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_33_project"
  ),
  "menura_35_join" AS (
    SELECT
      "MENURA.KEY_1",
      "$1.MENURA_KEY_1",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_29_project"
    LEFT JOIN "menura_34_project" ON "$1.MENURA_KEY_1" = "MENURA.KEY_1"
  ),
  "menura_36_project" AS (
    SELECT
      "MENURA.KEY_1" AS "MENURA.KEY_1",
      "$1.MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      CAST(CAST(coalesce(CAST("$1.MENURA_SUBQUERY_VALUE" AS BIGINT), CAST(CAST($3 AS BIGINT) AS BIGINT)) AS BIGINT) AS BIGINT) AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_35_join"
  ),
  "menura_37_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "$1.MENURA_SUBQUERY_VALUE" AS "dimension_2"
    FROM "menura_36_project"
  ),
  "menura_38_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "departments"
    FROM "menura_37_project"
  ),
  "menura_39_sort" AS (
    SELECT
      "deptno",
      "departments"
    FROM "menura_38_project"
    ORDER BY "deptno" ASC NULLS LAST
  )
SELECT
  "deptno",
  "departments"
FROM "menura_39_sort"
ORDER BY "deptno" ASC NULLS LAST