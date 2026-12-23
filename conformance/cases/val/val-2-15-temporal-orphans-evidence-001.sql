WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "sale_id" AS "SALE_ID",
      "sold_on" AS "SOLD_ON"
    FROM "shop"."sales"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "segment" AS "J1.SEGMENT",
      "valid_from" AS "J1.VALID_FROM",
      "valid_to" AS "J1.VALID_TO"
    FROM "shop"."customer_versions"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "SALE_ID",
      "J1.SEGMENT"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON ("menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."J1.CUSTOMER_ID") AND ("menura_2_scan"."J1.VALID_FROM" IS NOT NULL) AND ("menura_2_scan"."J1.VALID_FROM" <= "menura_1_scan"."SOLD_ON") AND ((NULLIF("menura_2_scan"."J1.VALID_TO", CAST('2099-12-31' AS DATE)) IS NULL OR "menura_1_scan"."SOLD_ON" < NULLIF("menura_2_scan"."J1.VALID_TO", CAST('2099-12-31' AS DATE))))
  ),
  "menura_4_aggregate" AS (
    SELECT
      "J1.SEGMENT" AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1",
      CAST(COUNT("SALE_ID") AS BIGINT) AS "metric_2_component_1"
    FROM "menura_3_join"
    GROUP BY 1
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "segment",
      "metric_1_component_1" AS "total_amount",
      "metric_2_component_1" AS "sale_count"
    FROM "menura_4_aggregate"
  )
SELECT
  "segment",
  "total_amount",
  "sale_count"
FROM "menura_5_project"