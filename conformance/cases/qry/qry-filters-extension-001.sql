WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "region" AS "J1.REGION"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_ID",
      "menura.row_identity",
      "J1.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."J1.CUSTOMER_ID"
  ),
  "menura_4_filter" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.REGION"
    FROM "menura_3_join"
    WHERE (("J1.REGION" <> CAST($1 AS VARCHAR)) AND ("AMOUNT" >= CAST($2 AS BIGINT))) AND ("ORDER_ID" <> CAST($3 AS BIGINT))
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.REGION"
    FROM "menura_4_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.REGION", "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "J1.REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_7_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "total_amount"
    FROM "menura_6_aggregate"
  )
SELECT
  "region",
  "total_amount"
FROM "menura_7_project"