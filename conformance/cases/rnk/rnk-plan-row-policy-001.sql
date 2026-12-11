WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "region" AS "REGION"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "REGION"
    FROM "menura_1_scan"
    WHERE TRUE AND (CAST(coalesce(CAST("REGION" AS VARCHAR), CAST('' AS VARCHAR)) AS VARCHAR) <> 'EAST')
  ),
  "menura_3_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "revenue"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "region",
      "revenue",
      CAST(RANK() OVER (ORDER BY "revenue" DESC NULLS LAST) AS BIGINT) AS "top"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "region",
      "revenue",
      "top"
    FROM "menura_5_rank"
    WHERE "top" <= 1
  )
SELECT
  "region",
  "revenue",
  "top"
FROM "menura_6_filter"