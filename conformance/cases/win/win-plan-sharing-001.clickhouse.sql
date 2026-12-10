WITH
  "menura_1_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_2_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_2_filter"
    WHERE ("INVOICE_DATE" >= {p1:Date32}) AND ("INVOICE_DATE" <= {p2:Date32})
  ),
  "menura_4_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("INVOICE_DATE")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_2_component_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_3_component_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_4_component_1"
    FROM "menura_3_filter"
    GROUP BY 1
  ),
  "menura_5_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_6_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_5_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_7_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_6_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_4_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICE_DATE")), "menura_keys"."menura_key_start") BETWEEN 0 AND 2
  ),
  "menura_8_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_7_window"
    GROUP BY 1
  ),
  "menura_9_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_8_aggregate"
  ),
  "menura_10_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."metric_4_component_1" AS "metric_4_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_4_aggregate" AS "menura_result"
    LEFT JOIN "menura_9_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_11_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_12_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_11_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_13_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_12_filter"
    WHERE ("INVOICE_DATE" >= {p1:Date32}) AND ("INVOICE_DATE" <= {p2:Date32})
  ),
  "menura_14_aggregate" AS (
    SELECT
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_13_filter"
  ),
  "menura_15_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_14_aggregate"
  ),
  "menura_16_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."metric_4_component_1" AS "metric_4_component_1",
      "menura_result"."context_1_component_1" AS "context_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_2_component_1"
    FROM "menura_10_lookup" AS "menura_result"
    LEFT JOIN "menura_15_present" AS "menura_context" ON TRUE
  ),
  "menura_17_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_18_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_17_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_19_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_18_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_4_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICE_DATE")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_20_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_19_window"
    GROUP BY 1
  ),
  "menura_21_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_20_aggregate"
  ),
  "menura_22_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."metric_4_component_1" AS "metric_4_component_1",
      "menura_result"."context_1_component_1" AS "context_1_component_1",
      "menura_result"."context_2_component_1" AS "context_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_3_component_1"
    FROM "menura_16_lookup" AS "menura_result"
    LEFT JOIN "menura_21_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_23_project" AS (
    SELECT
      "dimension_1" AS "invoice_date",
      "context_1_component_1" AS "billed_trailing",
      CAST(CASE WHEN toFloat64("context_2_component_1") = 0 THEN NULL ELSE toFloat64("metric_2_component_1") / toFloat64("context_2_component_1") END AS Nullable(Float64)) AS "billed_share",
      "context_1_component_1" AS "billed_trailing_again",
      "context_3_component_1" AS "billed_running"
    FROM "menura_22_lookup"
  )
SELECT
  "invoice_date",
  "billed_trailing",
  "billed_share",
  "billed_trailing_again",
  "billed_running"
FROM "menura_23_project"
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