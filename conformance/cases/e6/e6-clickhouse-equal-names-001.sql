WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "ORDERS_CUSTOMERS.CUSTOMER_ID",
      "region" AS "ORDERS_CUSTOMERS.REGION"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "ORDERS_CUSTOMERS.CUSTOMER_ID",
      "ORDERS_CUSTOMERS.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."ORDERS_CUSTOMERS.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "ORDERS_CUSTOMERS.CUSTOMER_ID",
      "ORDERS_CUSTOMERS.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "ORDERS_CUSTOMERS.REGION", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "ORDERS_CUSTOMERS.REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."returns"
  ),
  "menura_7_scan" AS (
    SELECT
      "customer_id" AS "RETURNS_CUSTOMERS.CUSTOMER_ID",
      "region" AS "RETURNS_CUSTOMERS.REGION"
    FROM "shop"."customers"
  ),
  "menura_8_join" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "RETURNS_CUSTOMERS.CUSTOMER_ID",
      "RETURNS_CUSTOMERS.REGION"
    FROM "menura_6_scan"
    LEFT JOIN "menura_7_scan" ON "menura_6_scan"."CUSTOMER_ID" = "menura_7_scan"."RETURNS_CUSTOMERS.CUSTOMER_ID"
  ),
  "menura_9_deduplicate" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "RETURNS_CUSTOMERS.CUSTOMER_ID",
      "RETURNS_CUSTOMERS.REGION"
    FROM "menura_8_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "RETURNS_CUSTOMERS.REGION", "menura.row_identity") = 1
  ),
  "menura_10_aggregate" AS (
    SELECT
      "RETURNS_CUSTOMERS.REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_2_component_1"
    FROM "menura_9_deduplicate"
    GROUP BY 1
  ),
  "menura_11_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_5_aggregate"
  ),
  "menura_12_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_10_aggregate"
  ),
  "menura_13_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_5_aggregate"
    UNION
    SELECT
      "dimension_1"
    FROM "menura_10_aggregate"
  ),
  "menura_14_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_13_keys" AS "menura_keys"
    LEFT JOIN "menura_11_present" AS "menura_branch_1" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_1"."dimension_1"
    LEFT JOIN "menura_12_present" AS "menura_branch_2" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_2"."dimension_1"
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "menura_output_1",
      "metric_1_component_1" AS "menura_output_2",
      "metric_2_component_1" AS "menura_output_3"
    FROM "menura_14_stitch"
  )
SELECT
  "menura_output_1" AS "region",
  "menura_output_2" AS "total",
  "menura_output_3" AS "Total"
FROM "menura_15_project"