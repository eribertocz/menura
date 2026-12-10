WITH
  "menura_1_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE",
      "invoice_id" AS "INVOICE_ID"
    FROM "shop"."invoices"
  ),
  "menura_2_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "INVOICE_ID"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("INVOICE_DATE")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_2_component_1",
      accurateCast(coalesce(count("INVOICE_ID"), 0), 'Nullable(Int64)') AS "metric_3_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_5_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_5_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICE_DATE")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_7_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_6_window"
    GROUP BY 1
  ),
  "menura_8_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_7_aggregate"
  ),
  "menura_9_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_3_aggregate" AS "menura_result"
    LEFT JOIN "menura_8_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_10_scan" AS (
    SELECT
      "invoice_date" AS "INVOICE_DATE",
      "invoice_id" AS "INVOICE_ID"
    FROM "shop"."invoices"
  ),
  "menura_11_filter" AS (
    SELECT
      "INVOICE_DATE",
      "INVOICE_ID"
    FROM "menura_10_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_12_window" AS (
    SELECT
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_rows"."INVOICE_ID" AS "INVOICE_ID",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_11_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICE_DATE")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_13_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(coalesce(count("INVOICE_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_12_window"
    GROUP BY 1
  ),
  "menura_14_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_15_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."context_1_component_1" AS "context_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "context_2_component_1"
    FROM "menura_9_lookup" AS "menura_result"
    LEFT JOIN "menura_14_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_16_project" AS (
    SELECT
      "dimension_1" AS "invoice_date",
      "metric_1_component_1" AS "billed",
      "context_1_component_1" AS "billed_running",
      "context_2_component_1" AS "invoice_count_running"
    FROM "menura_15_lookup"
  )
SELECT
  "invoice_date",
  "billed",
  "billed_running",
  "invoice_count_running"
FROM "menura_16_project"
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