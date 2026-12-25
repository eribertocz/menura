WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "revenue_sum" AS "REVENUE_SUM",
      "status" AS "STATUS"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_2_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "REVENUE_SUM",
      "STATUS"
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
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM",
      "menura_row"."STATUS" AS "STATUS"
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
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM",
      "menura_row"."STATUS" AS "STATUS"
    FROM "menura_8_semijoin" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_aggregate" AS (
    SELECT
      "STATUS" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("REVENUE_SUM")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_13_semijoin"
    GROUP BY 1
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_14_aggregate"
  ),
  "menura_16_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_15_project"
  ),
  "menura_17_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.measure_1" AS "MENURA.MEASURE_1"
    FROM "menura_16_project"
  ),
  "menura_18_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "status" AS "STATUS"
    FROM "shop"."orders"
  ),
  "menura_19_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "STATUS"
    FROM "menura_18_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_20_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_21_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_22_filter" AS (
    SELECT
      "ID"
    FROM "menura_21_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_23_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_20_scan"
    GROUP BY 1
  ),
  "menura_24_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_22_filter"
    GROUP BY 1
  ),
  "menura_25_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."STATUS" AS "STATUS"
    FROM "menura_19_filter" AS "menura_row"
    JOIN "menura_23_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_24_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_26_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_27_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_28_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_26_scan"
    GROUP BY 1
  ),
  "menura_29_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_27_scan"
    GROUP BY 1
  ),
  "menura_30_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."STATUS" AS "STATUS"
    FROM "menura_25_semijoin" AS "menura_row"
    JOIN "menura_28_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_29_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_31_project" AS (
    SELECT
      "STATUS" AS "dimension_1"
    FROM "menura_30_semijoin"
  ),
  "menura_32_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1"
    FROM "menura_31_project"
  ),
  "menura_33_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1"
    FROM "menura_32_project"
  ),
  "menura_34_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_33_project"
    GROUP BY 1
  ),
  "menura_35_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_34_aggregate"
  ),
  "menura_36_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_35_project"
  ),
  "menura_37_project" AS (
    SELECT
      "menura.key_1" AS "$RAW.MENURA.KEY_1",
      "menura.raw_1" AS "$RAW.MENURA.RAW_1"
    FROM "menura_36_project"
  ),
  "menura_38_join" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.RAW_1"
    FROM "menura_17_project"
    CROSS JOIN "menura_37_project"
    WHERE coalesce("MENURA.KEY_1" = "$RAW.MENURA.KEY_1", "MENURA.KEY_1" IS NULL AND "$RAW.MENURA.KEY_1" IS NULL)
  ),
  "menura_39_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "$RAW.MENURA.RAW_1" AS "dimension_2",
      "MENURA.MEASURE_1" AS "dimension_3"
    FROM "menura_38_join"
  ),
  "menura_40_project" AS (
    SELECT
      "dimension_1" AS "status",
      "dimension_2" AS "order_rows",
      "dimension_3" AS "revenue"
    FROM "menura_39_project"
  ),
  "menura_41_sort" AS (
    SELECT
      "status",
      "order_rows",
      "revenue"
    FROM "menura_40_project"
    ORDER BY "status" ASC NULLS LAST
  )
SELECT
  "status",
  "order_rows",
  "revenue"
FROM "menura_41_sort"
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