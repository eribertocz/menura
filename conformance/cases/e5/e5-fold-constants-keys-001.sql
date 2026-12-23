WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE FALSE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "segment" AS "J1.SEGMENT"
    FROM "shop"."customers"
  ),
  "menura_4_filter" AS (
    SELECT
      "J1.CUSTOMER_ID",
      "J1.SEGMENT"
    FROM "menura_3_scan"
    WHERE FALSE AND TRUE
  ),
  "menura_5_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_ID",
      "J1.SEGMENT"
    FROM "menura_2_filter"
    LEFT JOIN "menura_4_filter" ON "menura_2_filter"."CUSTOMER_ID" = "menura_4_filter"."J1.CUSTOMER_ID"
  ),
  "menura_6_aggregate" AS (
    SELECT
      "J1.SEGMENT" AS "dimension_1",
      CAST(COUNT("ORDER_ID") AS BIGINT) AS "metric_1_component_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_2_component_1"
    FROM "menura_5_join"
    GROUP BY 1
  ),
  "menura_7_project" AS (
    SELECT
      "dimension_1" AS "segment",
      "metric_1_component_1" AS "order_count",
      "metric_2_component_1" AS "total_amount"
    FROM "menura_6_aggregate"
  )
SELECT
  "segment",
  "order_count",
  "total_amount"
FROM "menura_7_project"