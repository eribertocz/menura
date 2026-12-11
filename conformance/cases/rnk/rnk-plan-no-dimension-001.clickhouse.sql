WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_2_filter"
  ),
  "menura_4_project" AS (
    SELECT
      "metric_1_component_1" AS "revenue"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "revenue",
      accurateCast(rank() OVER (ORDER BY "revenue" DESC NULLS LAST), 'Int64') AS "position"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "revenue",
      "position"
    FROM "menura_5_rank"
    WHERE "position" <= toInt64(1)
  )
SELECT
  "revenue",
  "position"
FROM "menura_6_filter"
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