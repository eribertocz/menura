WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "status" AS "STATUS",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "STATUS",
      "menura.row_identity"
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
      "menura_row"."AMOUNT",
      "menura_row"."CUSTOMER_ID",
      "menura_row"."ORDER_ID",
      "menura_row"."STATUS",
      "menura_row"."menura.row_identity"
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
      "menura_row"."AMOUNT",
      "menura_row"."CUSTOMER_ID",
      "menura_row"."ORDER_ID",
      "menura_row"."STATUS",
      "menura_row"."menura.row_identity"
    FROM "menura_8_semijoin" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_scan" AS (
    SELECT
      "order_id" AS "S.ORDER_ID",
      "weight" AS "S.WEIGHT",
      ROW_NUMBER() OVER () AS "S.menura.row_identity"
    FROM "shop"."shipments"
  ),
  "menura_15_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."orders"
  ),
  "menura_16_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID"
    FROM "shop"."orders"
  ),
  "menura_17_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID"
    FROM "menura_16_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_18_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_19_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_20_filter" AS (
    SELECT
      "ID"
    FROM "menura_19_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_21_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_18_scan"
    GROUP BY 1
  ),
  "menura_22_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_20_filter"
    GROUP BY 1
  ),
  "menura_23_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID",
      "menura_row"."ORDER_ID"
    FROM "menura_17_filter" AS "menura_row"
    JOIN "menura_21_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_22_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_24_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_15_scan"
    GROUP BY 1
  ),
  "menura_25_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_23_semijoin"
    GROUP BY 1
  ),
  "menura_26_semijoin" AS (
    SELECT
      "menura_row"."S.ORDER_ID",
      "menura_row"."S.WEIGHT",
      "menura_row"."S.menura.row_identity"
    FROM "menura_14_scan" AS "menura_row"
    JOIN "menura_24_related" AS "menura_related" ON "menura_row"."S.ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_25_visible" AS "menura_visible" ON "menura_row"."S.ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_27_join" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "STATUS",
      "menura.row_identity",
      "S.ORDER_ID",
      "S.WEIGHT",
      "S.menura.row_identity"
    FROM "menura_13_semijoin"
    INNER JOIN "menura_26_semijoin" ON "S.ORDER_ID" = "ORDER_ID"
  ),
  "menura_28_aggregate" AS (
    SELECT
      "STATUS" AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1",
      CAST(SUM("S.WEIGHT") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_27_join"
    GROUP BY 1
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "status",
      "metric_1_component_1" AS "revenue",
      "metric_2_component_1" AS "weight"
    FROM "menura_28_aggregate"
  ),
  "menura_30_sort" AS (
    SELECT
      "status",
      "revenue",
      "weight"
    FROM "menura_29_project"
    ORDER BY "status" ASC NULLS LAST
  )
SELECT
  "status",
  "revenue",
  "weight"
FROM "menura_30_sort"
ORDER BY "status" ASC NULLS LAST