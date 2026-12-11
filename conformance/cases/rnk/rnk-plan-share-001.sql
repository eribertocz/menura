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
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_2_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_scan" AS (
    SELECT
      "amount" AS "AMOUNT"
    FROM "shop"."sales"
  ),
  "menura_5_filter" AS (
    SELECT
      "AMOUNT"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_aggregate" AS (
    SELECT
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_5_filter"
  ),
  "menura_7_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_6_aggregate"
  ),
  "menura_8_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_3_aggregate" AS "menura_result"
    LEFT JOIN "menura_7_present" AS "menura_context" ON TRUE
  ),
  "menura_9_project" AS (
    SELECT
      "dimension_1" AS "product",
      "metric_1_component_1" AS "revenue",
      CAST(CASE WHEN CAST("context_1_component_1" AS DOUBLE) = 0 THEN NULL ELSE CAST("metric_2_component_1" AS DOUBLE) / CAST("context_1_component_1" AS DOUBLE) END AS DOUBLE) AS "revenue_share"
    FROM "menura_8_lookup"
  ),
  "menura_10_rank" AS (
    SELECT
      "product",
      "revenue",
      "revenue_share",
      CAST(RANK() OVER (ORDER BY "revenue" DESC NULLS LAST) AS BIGINT) AS "top"
    FROM "menura_9_project"
  ),
  "menura_11_filter" AS (
    SELECT
      "product",
      "revenue",
      "revenue_share",
      "top"
    FROM "menura_10_rank"
    WHERE "top" <= 3
  )
SELECT
  "product",
  "revenue",
  "revenue_share",
  "top"
FROM "menura_11_filter"