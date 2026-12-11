WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT",
      "sold_on" AS "SOLD_ON"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "SOLD_ON"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "SOLD_ON") AS DATE) AS "dimension_1",
      "PRODUCT" AS "dimension_2",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "sold_on",
      "dimension_2" AS "product",
      "metric_1_component_1" AS "revenue"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "sold_on",
      "product",
      "revenue",
      CAST(RANK() OVER (PARTITION BY "sold_on" ORDER BY "revenue" DESC NULLS LAST, "product" ASC NULLS LAST) AS BIGINT) AS "best"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "sold_on",
      "product",
      "revenue",
      "best"
    FROM "menura_5_rank"
    WHERE "best" <= 1
  )
SELECT
  "sold_on",
  "product",
  "revenue",
  "best"
FROM "menura_6_filter"