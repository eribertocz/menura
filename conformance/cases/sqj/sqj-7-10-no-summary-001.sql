WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "revenue_sum" AS "REVENUE_SUM"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_2_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "REVENUE_SUM"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_4_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_5_filter" AS (
    SELECT
      "ID"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_10_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_11_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_9_scan"
    GROUP BY 1
  ),
  "menura_12_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_10_scan"
    GROUP BY 1
  ),
  "menura_13_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_8_semijoin" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_scan" AS (
    SELECT
      "id" AS "C.ID",
      "region" AS "C.REGION"
    FROM "shop"."customers"
  ),
  "menura_15_filter" AS (
    SELECT
      "C.ID",
      "C.REGION"
    FROM "menura_14_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_16_join" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "REVENUE_SUM",
      "C.ID",
      "C.REGION"
    FROM "menura_13_semijoin"
    LEFT JOIN "menura_15_filter" ON "CUSTOMER_ID" = "C.ID"
  ),
  "menura_17_aggregate" AS (
    SELECT
      "C.REGION" AS "dimension_1",
      CAST(SUM("REVENUE_SUM") AS HUGEINT) AS "metric_1_component_1",
      CAST(SUM("REVENUE_SUM") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_16_join"
    GROUP BY 1
  ),
  "menura_18_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_19_filter" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "menura.row_identity"
    FROM "menura_18_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_20_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_21_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_20_scan"
    GROUP BY 1
  ),
  "menura_22_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_23_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_19_filter" AS "menura_row"
    JOIN "menura_21_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_22_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_24_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_25_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_24_scan"
    GROUP BY 1
  ),
  "menura_26_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_10_scan"
    GROUP BY 1
  ),
  "menura_27_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_23_semijoin" AS "menura_row"
    JOIN "menura_25_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_26_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_28_aggregate" AS (
    SELECT
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_27_semijoin"
  ),
  "menura_29_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_28_aggregate"
  ),
  "menura_30_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_17_aggregate" AS "menura_result"
    LEFT JOIN "menura_29_present" AS "menura_context" ON TRUE
  ),
  "menura_31_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "revenue",
      CAST(CASE WHEN CAST("context_1_component_1" AS DOUBLE) = 0 THEN NULL ELSE CAST("metric_2_component_1" AS DOUBLE) / CAST("context_1_component_1" AS DOUBLE) END AS DOUBLE) AS "share"
    FROM "menura_30_lookup"
  ),
  "menura_32_sort" AS (
    SELECT
      "region",
      "revenue",
      "share"
    FROM "menura_31_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "revenue",
  "share"
FROM "menura_32_sort"
ORDER BY "region" ASC NULLS LAST