WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_2_filter"
  ),
  "menura_4_project" AS (
    SELECT
      "metric_1_component_1" AS "revenue"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "revenue",
      CAST(RANK() OVER (ORDER BY "revenue" DESC NULLS LAST) AS BIGINT) AS "position"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "revenue",
      "position"
    FROM "menura_5_rank"
    WHERE "position" <= 1
  )
SELECT
  "revenue",
  "position"
FROM "menura_6_filter"