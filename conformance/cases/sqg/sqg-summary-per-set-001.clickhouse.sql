WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "status" AS "STATUS",
      "store_id" AS "STORE_ID"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "STATUS",
      "STORE_ID"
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
      "menura_row"."AMOUNT" AS "AMOUNT",
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."STATUS" AS "STATUS",
      "menura_row"."STORE_ID" AS "STORE_ID"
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
      "menura_row"."AMOUNT" AS "AMOUNT",
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."STATUS" AS "STATUS",
      "menura_row"."STORE_ID" AS "STORE_ID"
    FROM "menura_8_semijoin" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_aggregate" AS (
    SELECT
      "STATUS" AS "dimension_1",
      "STORE_ID" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_13_semijoin"
    GROUP BY 1, 2
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "status",
      "dimension_2" AS "store_id",
      "metric_1_component_1" AS "revenue"
    FROM "menura_14_aggregate"
  ),
  "menura_16_project" AS (
    SELECT
      "status" AS "status",
      "store_id" AS "store_id",
      "revenue" AS "revenue"
    FROM "menura_15_project"
  ),
  "menura_17_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "revenue_sum" AS "REVENUE_SUM",
      "status" AS "STATUS"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_18_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "REVENUE_SUM",
      "STATUS"
    FROM "menura_17_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_19_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_20_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_21_filter" AS (
    SELECT
      "ID"
    FROM "menura_20_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_22_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_19_scan"
    GROUP BY 1
  ),
  "menura_23_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_21_filter"
    GROUP BY 1
  ),
  "menura_24_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM",
      "menura_row"."STATUS" AS "STATUS"
    FROM "menura_18_filter" AS "menura_row"
    JOIN "menura_22_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_23_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_25_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_26_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_27_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_25_scan"
    GROUP BY 1
  ),
  "menura_28_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_26_scan"
    GROUP BY 1
  ),
  "menura_29_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM",
      "menura_row"."STATUS" AS "STATUS"
    FROM "menura_24_semijoin" AS "menura_row"
    JOIN "menura_27_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_28_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_30_aggregate" AS (
    SELECT
      "STATUS" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("REVENUE_SUM")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_29_semijoin"
    GROUP BY 1
  ),
  "menura_31_project" AS (
    SELECT
      "dimension_1" AS "status",
      "metric_1_component_1" AS "revenue"
    FROM "menura_30_aggregate"
  ),
  "menura_32_project" AS (
    SELECT
      "status" AS "status",
      accurateCast(NULL, 'Nullable(Int32)') AS "store_id",
      "revenue" AS "revenue"
    FROM "menura_31_project"
  ),
  "menura_33_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "revenue_sum" AS "REVENUE_SUM"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_34_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "REVENUE_SUM"
    FROM "menura_33_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_35_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_36_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_37_filter" AS (
    SELECT
      "ID"
    FROM "menura_36_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_38_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_35_scan"
    GROUP BY 1
  ),
  "menura_39_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_37_filter"
    GROUP BY 1
  ),
  "menura_40_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM"
    FROM "menura_34_filter" AS "menura_row"
    JOIN "menura_38_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_39_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_41_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_42_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_43_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_41_scan"
    GROUP BY 1
  ),
  "menura_44_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_42_scan"
    GROUP BY 1
  ),
  "menura_45_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM"
    FROM "menura_40_semijoin" AS "menura_row"
    JOIN "menura_43_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_44_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_46_aggregate" AS (
    SELECT
      accurateCast(sumOrNull(toInt256("REVENUE_SUM")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_45_semijoin"
  ),
  "menura_47_project" AS (
    SELECT
      "metric_1_component_1" AS "revenue"
    FROM "menura_46_aggregate"
  ),
  "menura_48_project" AS (
    SELECT
      CAST(NULL AS Nullable(String)) AS "status",
      accurateCast(NULL, 'Nullable(Int32)') AS "store_id",
      "revenue" AS "revenue"
    FROM "menura_47_project"
  ),
  "menura_49_concatenate" AS (
    SELECT
      "status",
      "store_id",
      "revenue"
    FROM "menura_16_project"
    UNION ALL
    SELECT
      "status",
      "store_id",
      "revenue"
    FROM "menura_32_project"
    UNION ALL
    SELECT
      "status",
      "store_id",
      "revenue"
    FROM "menura_48_project"
  ),
  "menura_50_sort" AS (
    SELECT
      "status",
      "store_id",
      "revenue"
    FROM "menura_49_concatenate"
    ORDER BY "status" ASC NULLS LAST, "store_id" ASC NULLS LAST
  )
SELECT
  "status",
  "store_id",
  "revenue"
FROM "menura_50_sort"
ORDER BY "status" ASC NULLS LAST, "store_id" ASC NULLS LAST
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