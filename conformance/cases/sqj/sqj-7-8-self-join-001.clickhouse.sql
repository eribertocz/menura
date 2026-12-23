WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "parent_id" AS "PARENT_ID",
      "revenue_sum" AS "REVENUE_SUM"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_2_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "PARENT_ID",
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
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."PARENT_ID" AS "PARENT_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM"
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
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_9_scan"
    GROUP BY 1
  ),
  "menura_12_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_scan"
    GROUP BY 1
  ),
  "menura_13_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."PARENT_ID" AS "PARENT_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM"
    FROM "menura_8_semijoin" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_scan" AS (
    SELECT
      "customer_id" AS "P.CUSTOMER_ID",
      "order_id" AS "P.ORDER_ID",
      "status" AS "P.STATUS"
    FROM "shop"."orders"
  ),
  "menura_15_filter" AS (
    SELECT
      "P.CUSTOMER_ID",
      "P.ORDER_ID",
      "P.STATUS"
    FROM "menura_14_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_16_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_17_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_18_filter" AS (
    SELECT
      "ID"
    FROM "menura_17_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_19_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_scan"
    GROUP BY 1
  ),
  "menura_20_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_18_filter"
    GROUP BY 1
  ),
  "menura_21_semijoin" AS (
    SELECT
      "menura_row"."P.CUSTOMER_ID" AS "P.CUSTOMER_ID",
      "menura_row"."P.ORDER_ID" AS "P.ORDER_ID",
      "menura_row"."P.STATUS" AS "P.STATUS"
    FROM "menura_15_filter" AS "menura_row"
    JOIN "menura_19_related" AS "menura_related" ON "menura_row"."P.CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_20_visible" AS "menura_visible" ON "menura_row"."P.CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_22_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_23_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_24_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_22_scan"
    GROUP BY 1
  ),
  "menura_25_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_23_scan"
    GROUP BY 1
  ),
  "menura_26_semijoin" AS (
    SELECT
      "menura_row"."P.CUSTOMER_ID" AS "P.CUSTOMER_ID",
      "menura_row"."P.ORDER_ID" AS "P.ORDER_ID",
      "menura_row"."P.STATUS" AS "P.STATUS"
    FROM "menura_21_semijoin" AS "menura_row"
    JOIN "menura_24_related" AS "menura_related" ON "menura_row"."P.ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_25_visible" AS "menura_visible" ON "menura_row"."P.ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_27_join" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "PARENT_ID",
      "REVENUE_SUM",
      "P.CUSTOMER_ID",
      "P.ORDER_ID",
      "P.STATUS"
    FROM "menura_13_semijoin"
    LEFT JOIN "menura_26_semijoin" ON "PARENT_ID" = "P.ORDER_ID"
  ),
  "menura_28_aggregate" AS (
    SELECT
      "P.STATUS" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("REVENUE_SUM")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_27_join"
    GROUP BY 1
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "status",
      "metric_1_component_1" AS "revenue"
    FROM "menura_28_aggregate"
  ),
  "menura_30_sort" AS (
    SELECT
      "status",
      "revenue"
    FROM "menura_29_project"
    ORDER BY "status" ASC NULLS LAST
  )
SELECT
  "status",
  "revenue"
FROM "menura_30_sort"
ORDER BY "status" ASC NULLS LAST
SETTINGS
  join_use_nulls = 1,
  transform_null_in = 0,
  prefer_column_name_to_alias = 1,
  enable_positional_arguments = 1,
  short_circuit_function_evaluation = 'force_enable',
  enable_extended_results_for_datetime_functions = 1,
  aggregate_functions_null_for_empty = 1,
  decimal_check_overflow = 1,
  use_variant_as_common_type = 0