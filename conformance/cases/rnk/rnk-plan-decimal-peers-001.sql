WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      "PRODUCT" AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "product",
      CAST(CAST(round("metric_1_component_1", 0) AS DECIMAL(38,0)) AS DECIMAL(38,0)) AS "revenue_rounded"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "product",
      "revenue_rounded",
      CAST(RANK() OVER (ORDER BY "revenue_rounded" DESC NULLS LAST) AS BIGINT) AS "position"
    FROM "menura_4_project"
  )
SELECT
  "product",
  "revenue_rounded",
  "position"
FROM "menura_5_rank"