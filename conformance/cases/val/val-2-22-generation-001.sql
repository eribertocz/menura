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
      "SALE_ID" AS "dimension_1",
      "J1.SEGMENT" AS "dimension_2",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_3_join"
    GROUP BY 1, 2
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "sale_id",
      "dimension_2" AS "segment",
      "metric_1_component_1" AS "total_amount"
    FROM "menura_4_aggregate"
  )
SELECT
  "sale_id",
  "segment",
  "total_amount"
FROM "menura_5_project"