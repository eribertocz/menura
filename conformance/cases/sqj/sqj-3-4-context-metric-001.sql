WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "status" AS "STATUS",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "STATUS",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND ("STATUS" <> 'void')
  ),
  "menura_3_scan" AS (
    SELECT
      "customer_id" AS "C.CUSTOMER_ID",
      "region" AS "C.REGION"
    FROM "shop"."customers"
  ),
  "menura_4_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "C.REGION"
    FROM "menura_2_filter"
    INNER JOIN "menura_3_scan" ON "CUSTOMER_ID" = "C.CUSTOMER_ID"
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "AMOUNT",
      "C.REGION"
    FROM "menura_4_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "C.REGION", "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "C.REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_7_scan" AS (
    SELECT
      "customer_id" AS "C.CUSTOMER_ID"
    FROM "shop"."customers"
  ),
  "menura_8_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity"
    FROM "menura_2_filter"
    INNER JOIN "menura_7_scan" ON "CUSTOMER_ID" = "C.CUSTOMER_ID"
  ),
  "menura_9_deduplicate" AS (
    SELECT
      "AMOUNT"
    FROM "menura_8_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.row_identity") = 1
  ),
  "menura_10_aggregate" AS (
    SELECT
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_9_deduplicate"
  ),
  "menura_11_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_10_aggregate"
  ),
  "menura_12_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_6_aggregate" AS "menura_result"
    LEFT JOIN "menura_11_present" AS "menura_context" ON TRUE
  ),
  "menura_13_project" AS (
    SELECT
      "dimension_1" AS "region",
      CAST(CASE WHEN CAST("context_1_component_1" AS DOUBLE) = 0 THEN NULL ELSE CAST("metric_1_component_1" AS DOUBLE) / CAST("context_1_component_1" AS DOUBLE) END AS DOUBLE) AS "share"
    FROM "menura_12_lookup"
  ),
  "menura_14_sort" AS (
    SELECT
      "region",
      "share"
    FROM "menura_13_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "share"
FROM "menura_14_sort"
ORDER BY "region" ASC NULLS LAST