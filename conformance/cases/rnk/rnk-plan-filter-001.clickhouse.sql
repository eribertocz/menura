WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT",
      "region" AS "REGION"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "REGION"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "REGION"
    FROM "menura_2_filter"
    WHERE "PRODUCT" <> {p1:String}
  ),
  "menura_4_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      "PRODUCT" AS "dimension_2",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_3_filter"
    GROUP BY 1, 2
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "product",
      "metric_1_component_1" AS "revenue"
    FROM "menura_4_aggregate"
  ),
  "menura_6_rank" AS (
    SELECT
      "region",
      "product",
      "revenue",
      accurateCast(rank() OVER (PARTITION BY "region" ORDER BY "revenue" DESC NULLS LAST, "product" ASC NULLS LAST), 'Int64') AS "top"
    FROM "menura_5_project"
  ),
  "menura_7_filter" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "top"
    FROM "menura_6_rank"
    WHERE "top" <= toInt64(1)
  )
SELECT
  "region",
  "product",
  "revenue",
  "top"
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