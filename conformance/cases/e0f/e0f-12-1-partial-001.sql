WITH
  "menura_1_scan" AS (
    SELECT
      "name" AS "NAME",
      "text_id" AS "TEXT_ID"
    FROM "shop"."texts"
  ),
  "menura_2_filter" AS (
    SELECT
      "NAME",
      "TEXT_ID"
    FROM "menura_1_scan"
    WHERE ("TEXT_ID" IN (CAST($1 AS BIGINT), CAST($2 AS BIGINT))) AND CAST(regexp_matches("NAME", CAST($3 AS VARCHAR)) AS BOOLEAN)
  ),
  "menura_3_aggregate" AS (
    SELECT
      "TEXT_ID" AS "dimension_1",
      "NAME" AS "dimension_2",
      CAST(COUNT("TEXT_ID") AS BIGINT) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "text_id",
      "dimension_2" AS "name",
      "metric_1_component_1" AS "text_count"
    FROM "menura_3_aggregate"
  )
SELECT
  "text_id",
  "name",
  "text_count"
FROM "menura_4_project"