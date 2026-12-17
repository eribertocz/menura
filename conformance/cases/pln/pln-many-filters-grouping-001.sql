WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "quantity" AS "QUANTITY",
      "region" AS "REGION",
      "sale_id" AS "SALE_ID",
      "voided" AS "VOIDED"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "QUANTITY",
      "REGION",
      "SALE_ID",
      "VOIDED"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "AMOUNT",
      "QUANTITY",
      "REGION",
      "SALE_ID",
      "VOIDED"
    FROM "menura_2_filter"
    WHERE (("QUANTITY" >= CAST($1 AS BIGINT)) AND ("AMOUNT" < CAST($2 AS BIGINT))) AND (("VOIDED" = CAST($3 AS BOOLEAN)) AND ("AMOUNT" > CAST($4 AS BIGINT)))
  ),
  "menura_4_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      CAST(COUNT("SALE_ID") AS BIGINT) AS "metric_1_component_1"
    FROM "menura_3_filter"
    GROUP BY 1
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "sale_count"
    FROM "menura_4_aggregate"
  )
SELECT
  "region",
  "sale_count"
FROM "menura_5_project"