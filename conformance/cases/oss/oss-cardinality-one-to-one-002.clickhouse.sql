WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."customers"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_PROFILE.CUSTOMER_ID",
      "tier" AS "CUSTOMER_PROFILE.TIER"
    FROM "shop"."profiles"
  ),
  "menura_3_join" AS (
    SELECT
      "CUSTOMER_ID",
      "menura.row_identity",
      "CUSTOMER_PROFILE.CUSTOMER_ID",
      "CUSTOMER_PROFILE.TIER"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."CUSTOMER_PROFILE.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "menura.row_identity",
      "CUSTOMER_PROFILE.CUSTOMER_ID",
      "CUSTOMER_PROFILE.TIER"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "CUSTOMER_PROFILE.TIER", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "CUSTOMER_PROFILE.TIER" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "tier",
      "metric_1_component_1" AS "customer_count"
    FROM "menura_5_aggregate"
  )
SELECT
  "tier",
  "customer_count"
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