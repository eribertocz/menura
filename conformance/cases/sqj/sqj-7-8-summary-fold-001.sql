WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "revenue_sum" AS "REVENUE_SUM"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_2_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "REVENUE_SUM"
    FROM "menura_1_scan"
    WHERE FALSE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "id" AS "C.ID",
      "region" AS "C.REGION"
    FROM "shop"."customers"
  ),
  "menura_4_join" AS (
    SELECT
      "CUSTOMER_ID",
      "REVENUE_SUM",
      "C.ID",
      "C.REGION"
    FROM "menura_2_filter"
    LEFT JOIN "menura_3_scan" ON "CUSTOMER_ID" = "C.ID"
  ),
  "menura_5_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "REVENUE_SUM",
      "C.ID",
      "C.REGION"
    FROM "menura_4_join"
    WHERE FALSE
  ),
  "menura_6_aggregate" AS (
    SELECT
      "C.REGION" AS "dimension_1",
      CAST(SUM("REVENUE_SUM") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_7_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "revenue"
    FROM "menura_6_aggregate"
  ),
  "menura_8_sort" AS (
    SELECT
      "region",
      "revenue"
    FROM "menura_7_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "revenue"
FROM "menura_8_sort"
ORDER BY "region" ASC NULLS LAST