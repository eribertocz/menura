WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      CAST("amount" AS Nullable(Decimal(38, 2))) AS "CENTS_AMOUNT",
      "status" AS "STATUS"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "CENTS_AMOUNT",
      "STATUS"
    FROM "menura_1_scan"
    WHERE "CENTS_AMOUNT" = {p1:Decimal(5, 4)} OR "CENTS_AMOUNT" = {p2:Int64} OR "CENTS_AMOUNT" = {p3:Decimal(34, 0)}
  ),
  "menura_3_aggregate" AS (
    SELECT
      "STATUS" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "status",
      "metric_1_component_1" AS "total_amount"
    FROM "menura_3_aggregate"
  )
SELECT
  "status",
  "total_amount"
FROM "menura_4_project"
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