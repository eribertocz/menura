WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "revenue_sum" AS "REVENUE_SUM"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_2_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "REVENUE_SUM"
    FROM "menura_1_scan"
    WHERE FALSE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "id" AS "C.ID",
      "region" AS "C.REGION"
    FROM "shop"."customers"
  ),
  "menura_4_join" AS (
    SELECT
      "CUSTOMER_ID",
      "REVENUE_SUM",
      "C.ID",
      "C.REGION"
    FROM "menura_2_filter"
    LEFT JOIN "menura_3_scan" ON "CUSTOMER_ID" = "C.ID"
  ),
  "menura_5_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "REVENUE_SUM",
      "C.ID",
      "C.REGION"
    FROM "menura_4_join"
    WHERE FALSE
  ),
  "menura_6_aggregate" AS (
    SELECT
      "C.REGION" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("REVENUE_SUM")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_7_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "revenue"
    FROM "menura_6_aggregate"
  ),
  "menura_8_sort" AS (
    SELECT
      "region",
      "revenue"
    FROM "menura_7_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "revenue"
FROM "menura_8_sort"
ORDER BY "region" ASC NULLS LAST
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