WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sale_date" AS "SALE_DATE"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "SALE_DATE"
    FROM "menura_1_scan"
    WHERE ("SALE_DATE" >= {p1:Date32}) AND ("SALE_DATE" <= {p2:Date32})
  ),
  "menura_3_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("SALE_DATE")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_2_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_3_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sale_date" AS "SALE_DATE"
    FROM "shop"."sales"
  ),
  "menura_5_window" AS (
    SELECT
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."SALE_DATE" AS "SALE_DATE",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_4_scan" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."SALE_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."SALE_DATE")), "menura_keys"."menura_key_start") BETWEEN 0 AND 2
  ),
  "menura_6_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_5_window"
    GROUP BY 1
  ),
  "menura_7_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_6_aggregate"
  ),
  "menura_8_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_3_aggregate" AS "menura_result"
    LEFT JOIN "menura_7_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_9_project" AS (
    SELECT
      "dimension_1" AS "sale_date",
      "metric_1_component_1" AS "sales_total",
      "context_1_component_1" AS "sales_total_trailing",
      CAST(CASE WHEN toFloat64(toInt64(3)) = 0 THEN NULL ELSE toFloat64("context_1_component_1") / toFloat64(toInt64(3)) END AS Nullable(Float64)) AS "sales_monthly_mean"
    FROM "menura_8_lookup"
  )
SELECT
  "sale_date",
  "sales_total",
  "sales_total_trailing",
  "sales_monthly_mean"
FROM "menura_9_project"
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