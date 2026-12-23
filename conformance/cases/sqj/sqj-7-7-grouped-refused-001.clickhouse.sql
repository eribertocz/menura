WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "store_id" AS "STORE_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "STORE_ID",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "city" AS "S.CITY",
      "id" AS "S.ID"
    FROM "shop"."stores"
  ),
  "menura_4_join" AS (
    SELECT
      "AMOUNT",
      "STORE_ID",
      "menura.row_identity",
      "S.CITY",
      "S.ID"
    FROM "menura_2_filter"
    LEFT JOIN "menura_3_scan" ON "STORE_ID" = "S.ID"
  ),
  "menura_5_aggregate" AS (
    SELECT
      "S.CITY" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_4_join"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "city",
      "metric_1_component_1" AS "revenue"
    FROM "menura_5_aggregate"
  ),
  "menura_7_sort" AS (
    SELECT
      "city",
      "revenue"
    FROM "menura_6_project"
    ORDER BY "city" ASC NULLS LAST
  )
SELECT
  "city",
  "revenue"
FROM "menura_7_sort"
ORDER BY "city" ASC NULLS LAST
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