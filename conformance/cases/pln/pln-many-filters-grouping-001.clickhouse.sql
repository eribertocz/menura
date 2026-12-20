WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "quantity" AS "QUANTITY",
      "region" AS "REGION",
      "sale_id" AS "SALE_ID",
      "voided" AS "VOIDED"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "QUANTITY",
      "REGION",
      "SALE_ID",
      "VOIDED"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "AMOUNT",
      "QUANTITY",
      "REGION",
      "SALE_ID",
      "VOIDED"
    FROM "menura_2_filter"
    WHERE (("QUANTITY" >= {p1:Int64}) AND ("AMOUNT" < {p2:Int64})) AND (("VOIDED" = {p3:Bool}) AND ("AMOUNT" > {p4:Int64}))
  ),
  "menura_4_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      accurateCast(coalesce(count("SALE_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_3_filter"
    GROUP BY 1
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "sale_count"
    FROM "menura_4_aggregate"
  )
SELECT
  "region",
  "sale_count"
FROM "menura_5_project"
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