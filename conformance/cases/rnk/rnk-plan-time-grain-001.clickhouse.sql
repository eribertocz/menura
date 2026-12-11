WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT",
      "sold_on" AS "SOLD_ON"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "SOLD_ON"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("SOLD_ON")) AS "dimension_1",
      "PRODUCT" AS "dimension_2",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "sold_on",
      "dimension_2" AS "product",
      "metric_1_component_1" AS "revenue"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "sold_on",
      "product",
      "revenue",
      accurateCast(rank() OVER (PARTITION BY "sold_on" ORDER BY "revenue" DESC NULLS LAST, "product" ASC NULLS LAST), 'Int64') AS "best"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "sold_on",
      "product",
      "revenue",
      "best"
    FROM "menura_5_rank"
    WHERE "best" <= toInt64(1)
  )
SELECT
  "sold_on",
  "product",
  "revenue",
  "best"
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