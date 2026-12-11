WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT",
      "region" AS "REGION",
      "units" AS "UNITS"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "REGION",
      "UNITS"
    FROM "menura_1_scan"
    WHERE TRUE AND (CAST(coalesce(CAST("REGION" AS Nullable(String)), CAST('' AS Nullable(String))) AS Nullable(String)) <> 'EAST')
  ),
  "menura_3_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      "PRODUCT" AS "dimension_2",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("UNITS")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "product",
      "metric_1_component_1" AS "revenue",
      "metric_2_component_1" AS "units"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "units",
      accurateCast(rank() OVER (PARTITION BY "region" ORDER BY "revenue" DESC NULLS LAST), 'Int64') AS "rank_in_region",
      accurateCast(dense_rank() OVER (ORDER BY "product" ASC NULLS LAST), 'Int64') AS "product_position"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "units",
      "rank_in_region",
      "product_position"
    FROM "menura_5_rank"
    WHERE "rank_in_region" <= toInt64(1)
  )
SELECT
  "region",
  "product",
  "revenue",
  "units",
  "rank_in_region",
  "product_position"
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