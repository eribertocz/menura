WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT",
      "region" AS "REGION"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "REGION"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "REGION"
    FROM "menura_2_filter"
    WHERE "PRODUCT" <> CAST($1 AS VARCHAR)
  ),
  "menura_4_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      "PRODUCT" AS "dimension_2",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_3_filter"
    GROUP BY 1, 2
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "product",
      "metric_1_component_1" AS "revenue"
    FROM "menura_4_aggregate"
  ),
  "menura_6_rank" AS (
    SELECT
      "region",
      "product",
      "revenue",
      CAST(RANK() OVER (PARTITION BY "region" ORDER BY "revenue" DESC NULLS LAST, "product" ASC NULLS LAST) AS BIGINT) AS "top"
    FROM "menura_5_project"
  ),
  "menura_7_filter" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "top"
    FROM "menura_6_rank"
    WHERE "top" <= 1
  )
SELECT
  "region",
  "product",
  "revenue",
  "top"
FROM "menura_7_filter"