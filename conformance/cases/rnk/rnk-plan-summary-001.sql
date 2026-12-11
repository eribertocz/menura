WITH
  "menura_1_scan" AS (
    SELECT
      "amount_sum" AS "AMOUNT_SUM",
      "order_month" AS "ORDER_MONTH",
      "region" AS "REGION"
    FROM "shop"."orders_by_region_month"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT_SUM",
      "ORDER_MONTH",
      "REGION"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "AMOUNT_SUM",
      "ORDER_MONTH",
      "REGION"
    FROM "menura_2_filter"
    WHERE ("ORDER_MONTH" >= CAST($1 AS DATE)) AND ("ORDER_MONTH" <= CAST($2 AS DATE))
  ),
  "menura_4_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "ORDER_MONTH") AS DATE) AS "dimension_1",
      "REGION" AS "dimension_2",
      CAST(SUM("AMOUNT_SUM") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_3_filter"
    GROUP BY 1, 2
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "order_date",
      "dimension_2" AS "region",
      "metric_1_component_1" AS "total_amount"
    FROM "menura_4_aggregate"
  ),
  "menura_6_rank" AS (
    SELECT
      "order_date",
      "region",
      "total_amount",
      CAST(RANK() OVER (PARTITION BY "order_date" ORDER BY "total_amount" DESC NULLS LAST, "region" ASC NULLS LAST) AS BIGINT) AS "best_region"
    FROM "menura_5_project"
  ),
  "menura_7_filter" AS (
    SELECT
      "order_date",
      "region",
      "total_amount",
      "best_region"
    FROM "menura_6_rank"
    WHERE "best_region" <= 1
  )
SELECT
  "order_date",
  "region",
  "total_amount",
  "best_region"
FROM "menura_7_filter"