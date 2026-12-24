WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "order_date" AS "ORDER_DATE",
      "order_id" AS "ORDER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "order_id" AS "L.ORDER_ID"
    FROM "shop"."lines"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE",
      "ORDER_ID",
      "menura.row_identity",
      "L.ORDER_ID"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON "L.ORDER_ID" = "ORDER_ID"
  ),
  "menura_4_project" AS (
    SELECT
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "ORDER_ID" AS "ORDER_ID",
      "menura.row_identity" AS "menura.row_identity",
      "L.ORDER_ID" AS "L.ORDER_ID",
      CAST(CAST(date_trunc('month', "ORDER_DATE") AS DATE) AS DATE) AS "menura.dimension_1"
    FROM "menura_3_join"
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "AMOUNT",
      "menura.dimension_1"
    FROM "menura_4_project"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.dimension_1", "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_7_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE",
      "ORDER_ID",
      "menura.row_identity",
      "L.ORDER_ID"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON "L.ORDER_ID" = "ORDER_ID"
  ),
  "menura_8_project" AS (
    SELECT
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "ORDER_ID" AS "ORDER_ID",
      "menura.row_identity" AS "menura.row_identity",
      "L.ORDER_ID" AS "L.ORDER_ID",
      CAST(CAST(date_trunc('month', "ORDER_DATE") AS DATE) AS DATE) AS "menura.dimension_1"
    FROM "menura_7_join"
  ),
  "menura_9_todate" AS (
    SELECT
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."ORDER_DATE" AS "ORDER_DATE",
      "menura_rows"."ORDER_ID" AS "ORDER_ID",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."L.ORDER_ID" AS "L.ORDER_ID",
      "menura_rows"."menura.dimension_1" AS "menura.dimension_1",
      CAST("menura_series"."menura.start" AS DATE) AS "menura.period"
    FROM "menura_8_project" AS "menura_rows"
    CROSS JOIN generate_series(CAST(date_trunc('month', "menura_rows"."ORDER_DATE") AS TIMESTAMP), CAST(date_trunc('month', "menura_rows"."ORDER_DATE") AS TIMESTAMP) + INTERVAL 1 YEAR, INTERVAL 1 MONTH) AS "menura_series"("menura.start")
    WHERE "menura_rows"."ORDER_DATE" IS NOT NULL AND date_trunc('year', "menura_series"."menura.start") = date_trunc('year', CAST(date_trunc('month', "menura_rows"."ORDER_DATE") AS TIMESTAMP))
  ),
  "menura_10_deduplicate" AS (
    SELECT
      "AMOUNT",
      "menura.period"
    FROM "menura_9_todate"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY CAST(date_trunc('month', "menura.period") AS DATE), "menura.row_identity") = 1
  ),
  "menura_11_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_10_deduplicate"
    GROUP BY 1
  ),
  "menura_12_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_11_aggregate"
  ),
  "menura_13_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_6_aggregate" AS "menura_result"
    LEFT JOIN "menura_12_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "month",
      "metric_1_component_1" AS "sales",
      "context_1_component_1" AS "ytd"
    FROM "menura_13_lookup"
  ),
  "menura_15_sort" AS (
    SELECT
      "month",
      "sales",
      "ytd"
    FROM "menura_14_project"
    ORDER BY "month" ASC NULLS LAST
  )
SELECT
  "month",
  "sales",
  "ytd"
FROM "menura_15_sort"
ORDER BY "month" ASC NULLS LAST