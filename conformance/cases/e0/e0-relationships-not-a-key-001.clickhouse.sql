WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "promotion_code" AS "PROMOTION_CODE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "promotion_code" AS "J1.PROMOTION_CODE",
      "name" AS "J1.PROMOTION_NAME"
    FROM "shop"."promotions"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.PROMOTION_NAME"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."PROMOTION_CODE" = "menura_2_scan"."J1.PROMOTION_CODE"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.PROMOTION_NAME"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.PROMOTION_NAME", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "J1.PROMOTION_NAME" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "promotion_name",
      "metric_1_component_1" AS "total_amount"
    FROM "menura_5_aggregate"
  )
SELECT
  "promotion_name",
  "total_amount"
FROM "menura_6_project"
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