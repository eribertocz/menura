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
      "customer_id" AS "J1.CUSTOMER_ID",
      "region" AS "J1.REGION"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."J1.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.REGION", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "J1.REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "sales"
    FROM "menura_5_aggregate"
  ),
  "menura_7_project" AS (
    SELECT
      "region" AS "region",
      "sales" AS "sales",
      CAST(CAST($1 AS BIGINT) AS BIGINT) AS "g"
    FROM "menura_6_project"
  ),
  "menura_8_sort" AS (
    SELECT
      "region",
      "sales",
      "g"
    FROM "menura_7_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "sales",
  "g"
FROM "menura_8_sort"
ORDER BY "region" ASC NULLS LAST