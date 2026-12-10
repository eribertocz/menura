WITH
  "menura_1_scan" AS (
    SELECT
      "amount_sum" AS "AMOUNT_SUM",
      "order_month" AS "ORDER_MONTH"
    FROM "shop"."orders_by_region_month"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT_SUM",
      "ORDER_MONTH"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "AMOUNT_SUM",
      "ORDER_MONTH"
    FROM "menura_2_filter"
    WHERE ("ORDER_MONTH" >= {p1:Date32}) AND ("ORDER_MONTH" <= {p2:Date32})
  ),
  "menura_4_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("ORDER_MONTH")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT_SUM")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT_SUM")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_3_filter"
    GROUP BY 1
  ),
  "menura_5_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "order_date" AS "ORDER_DATE"
    FROM "shop"."orders"
  ),
  "menura_6_filter" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE"
    FROM "menura_5_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_7_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "order_date" AS "ORDER_DATE"
    FROM "shop"."orders"
  ),
  "menura_8_filter" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE"
    FROM "menura_7_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_9_filter" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE"
    FROM "menura_8_filter"
    WHERE ("ORDER_DATE" >= {p1:Date32}) AND ("ORDER_DATE" <= {p2:Date32})
  ),
  "menura_10_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("ORDER_DATE")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_9_filter"
    GROUP BY 1
  ),
  "menura_11_window" AS (
    SELECT
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."ORDER_DATE" AS "ORDER_DATE",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_6_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_10_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."ORDER_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."ORDER_DATE")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_12_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_11_window"
    GROUP BY 1
  ),
  "menura_13_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_12_aggregate"
  ),
  "menura_14_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_4_aggregate" AS "menura_result"
    LEFT JOIN "menura_13_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "order_date",
      "metric_1_component_1" AS "total_amount",
      "context_1_component_1" AS "total_amount_running"
    FROM "menura_14_lookup"
  )
SELECT
  "order_date",
  "total_amount",
  "total_amount_running"
FROM "menura_15_project"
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