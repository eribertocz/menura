WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "order_date" AS "ORDER_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "day" AS "C.DAY"
    FROM "shop"."calendar"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "C.DAY"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON "ORDER_DATE" = "C.DAY"
  ),
  "menura_4_project" AS (
    SELECT
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "menura.row_identity" AS "menura.row_identity",
      "C.DAY" AS "C.DAY",
      CAST(toDate32(toStartOfMonth("C.DAY")) AS Nullable(Date32)) AS "menura.dimension_1"
    FROM "menura_3_join"
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "AMOUNT",
      "menura.dimension_1"
    FROM "menura_4_project"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.dimension_1", "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_7_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_2_component_1" AS "metric_2_component_1",
      CAST(CAST(addMonths("dimension_1", toInt64(accurateCast(-toInt256(toInt64(1)), 'Nullable(Int128)'))) AS Nullable(Date32)) AS Nullable(Date32)) AS "context_1_shifted_time",
      CAST(TRUE AS Nullable(Bool)) AS "context_1_time_present"
    FROM "menura_6_aggregate"
  ),
  "menura_8_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_9_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1",
      CAST("dimension_1" IS NOT NULL AS Nullable(Bool)) AS "context_1_time_present"
    FROM "menura_8_aggregate"
  ),
  "menura_10_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      "context_1_time_present",
      TRUE AS "menura.present"
    FROM "menura_9_project"
  ),
  "menura_11_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."context_1_shifted_time" AS "context_1_shifted_time",
      "menura_result"."context_1_time_present" AS "context_1_time_present",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_7_project" AS "menura_result"
    LEFT JOIN "menura_10_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."context_1_shifted_time", "menura_context"."dimension_1") AND isNotDistinctFrom("menura_result"."context_1_time_present", "menura_context"."context_1_time_present")
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "month",
      "metric_1_component_1" AS "sales",
      "context_1_component_1" AS "prior"
    FROM "menura_11_lookup"
  ),
  "menura_13_sort" AS (
    SELECT
      "month",
      "sales",
      "prior"
    FROM "menura_12_project"
    ORDER BY "month" ASC NULLS LAST
  )
SELECT
  "month",
  "sales",
  "prior"
FROM "menura_13_sort"
ORDER BY "month" ASC NULLS LAST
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