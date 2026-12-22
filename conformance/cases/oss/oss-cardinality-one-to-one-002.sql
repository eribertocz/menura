WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."customers"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "tier" AS "J1.TIER"
    FROM "shop"."profiles"
  ),
  "menura_3_join" AS (
    SELECT
      "menura.row_identity",
      "J1.TIER"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."J1.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "J1.TIER"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.TIER", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "J1.TIER" AS "dimension_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "tier",
      "metric_1_component_1" AS "customer_count"
    FROM "menura_5_aggregate"
  )
SELECT
  "tier",
  "customer_count"
FROM "menura_6_project"