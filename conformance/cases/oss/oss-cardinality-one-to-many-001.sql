WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."visits"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMERS_TO_VISITS.CUSTOMER_ID",
      "region" AS "CUSTOMERS_TO_VISITS.REGION"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "CUSTOMER_ID",
      "menura.row_identity",
      "CUSTOMERS_TO_VISITS.CUSTOMER_ID",
      "CUSTOMERS_TO_VISITS.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."CUSTOMERS_TO_VISITS.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "menura.row_identity",
      "CUSTOMERS_TO_VISITS.CUSTOMER_ID",
      "CUSTOMERS_TO_VISITS.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "CUSTOMERS_TO_VISITS.REGION", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "CUSTOMERS_TO_VISITS.REGION" AS "dimension_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "visit_count"
    FROM "menura_5_aggregate"
  )
SELECT
  "region",
  "visit_count"
FROM "menura_6_project"