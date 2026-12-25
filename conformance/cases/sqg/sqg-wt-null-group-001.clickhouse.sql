WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "order_date" AS "ORDER_DATE"
    FROM "shop"."orders"
  ),
  "menura_2_aggregate" AS (
    SELECT
      toDate32(toStartOfYear("ORDER_DATE")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_1_scan"
    GROUP BY 1
  ),
  "menura_3_project" AS (
    SELECT
      "dimension_1" AS "order_date",
      "metric_1_component_1" AS "sales"
    FROM "menura_2_aggregate"
  ),
  "menura_4_project" AS (
    SELECT
      "order_date" AS "order_date",
      "sales" AS "sales",
      accurateCast({p1:Int64}, 'Nullable(Int64)') AS "g"
    FROM "menura_3_project"
  ),
  "menura_5_scan" AS (
    SELECT
      "amount" AS "AMOUNT"
    FROM "shop"."orders"
  ),
  "menura_6_aggregate" AS (
    SELECT
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_5_scan"
  ),
  "menura_7_project" AS (
    SELECT
      "metric_1_component_1" AS "sales"
    FROM "menura_6_aggregate"
  ),
  "menura_8_project" AS (
    SELECT
      CAST(NULL AS Nullable(Date32)) AS "order_date",
      "sales" AS "sales",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "g"
    FROM "menura_7_project"
  ),
  "menura_9_concatenate" AS (
    SELECT
      "order_date",
      "sales",
      "g"
    FROM "menura_4_project"
    UNION ALL
    SELECT
      "order_date",
      "sales",
      "g"
    FROM "menura_8_project"
  ),
  "menura_10_sort" AS (
    SELECT
      "order_date",
      "sales",
      "g"
    FROM "menura_9_concatenate"
    ORDER BY "order_date" ASC NULLS LAST, "g" ASC NULLS LAST
  ),
  "menura_11_limit" AS (
    SELECT
      "order_date",
      "sales",
      "g"
    FROM "menura_10_sort"
    ORDER BY "order_date" ASC NULLS LAST, "g" ASC NULLS LAST
    LIMIT 10
  )
SELECT
  "order_date",
  "sales",
  "g"
FROM "menura_11_limit"
ORDER BY "order_date" ASC NULLS LAST, "g" ASC NULLS LAST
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