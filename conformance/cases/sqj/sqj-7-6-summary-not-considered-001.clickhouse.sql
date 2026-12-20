WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."sales"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "C.CUSTOMER_ID",
      "segment" AS "C.SEGMENT"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "C.CUSTOMER_ID",
      "C.SEGMENT"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON ("CUSTOMER_ID" = "C.CUSTOMER_ID") AND ("C.SEGMENT" <> {p1:String})
  ),
  "menura_4_aggregate" AS (
    SELECT
      "C.SEGMENT" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_3_join"
    GROUP BY 1
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "segment",
      "metric_1_component_1" AS "total"
    FROM "menura_4_aggregate"
  ),
  "menura_6_sort" AS (
    SELECT
      "segment",
      "total"
    FROM "menura_5_project"
    ORDER BY "segment" ASC NULLS LAST
  )
SELECT
  "segment",
  "total"
FROM "menura_6_sort"
ORDER BY "segment" ASC NULLS LAST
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