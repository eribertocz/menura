WITH
  "menura_1_scan" AS (
    SELECT
      "amount_sum" AS "AMOUNT_SUM",
      "order_month" AS "ORDER_MONTH",
      "region" AS "REGION"
    FROM "shop"."orders_by_region_month"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT_SUM",
      "ORDER_MONTH",
      "REGION"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "AMOUNT_SUM",
      "ORDER_MONTH",
      "REGION"
    FROM "menura_2_filter"
    WHERE ("ORDER_MONTH" >= {p1:Date32}) AND ("ORDER_MONTH" <= {p2:Date32})
  ),
  "menura_4_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("ORDER_MONTH")) AS "dimension_1",
      "REGION" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT_SUM")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_3_filter"
    GROUP BY 1, 2
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "order_date",
      "dimension_2" AS "region",
      "metric_1_component_1" AS "total_amount"
    FROM "menura_4_aggregate"
  ),
  "menura_6_rank" AS (
    SELECT
      "order_date",
      "region",
      "total_amount",
      accurateCast(rank() OVER (PARTITION BY "order_date" ORDER BY "total_amount" DESC NULLS LAST, "region" ASC NULLS LAST), 'Int64') AS "best_region"
    FROM "menura_5_project"
  ),
  "menura_7_filter" AS (
    SELECT
      "order_date",
      "region",
      "total_amount",
      "best_region"
    FROM "menura_6_rank"
    WHERE "best_region" <= toInt64(1)
  )
SELECT
  "order_date",
  "region",
  "total_amount",
  "best_region"
FROM "menura_7_filter"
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