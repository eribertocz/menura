WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT",
      "region" AS "REGION",
      "units" AS "UNITS"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "REGION",
      "UNITS"
    FROM "menura_1_scan"
    WHERE TRUE AND (CAST(coalesce(CAST("REGION" AS VARCHAR), CAST('' AS VARCHAR)) AS VARCHAR) <> 'EAST')
  ),
  "menura_3_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      "PRODUCT" AS "dimension_2",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1",
      CAST(SUM("UNITS") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "product",
      "metric_1_component_1" AS "revenue",
      "metric_2_component_1" AS "units"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "units",
      CAST(RANK() OVER (PARTITION BY "region" ORDER BY "revenue" DESC NULLS LAST) AS BIGINT) AS "rank_in_region",
      CAST(DENSE_RANK() OVER (ORDER BY "product" ASC NULLS LAST) AS BIGINT) AS "product_position"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "units",
      "rank_in_region",
      "product_position"
    FROM "menura_5_rank"
    WHERE "rank_in_region" <= 1
  )
SELECT
  "region",
  "product",
  "revenue",
  "units",
  "rank_in_region",
  "product_position"
FROM "menura_6_filter"