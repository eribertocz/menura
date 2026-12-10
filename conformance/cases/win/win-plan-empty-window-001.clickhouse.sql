WITH
  "menura_1_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE",
      "invoice_id" AS "INVOICE_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."invoices"
  ),
  "menura_2_scan" AS (
    SELECT
      "day" AS "INVOICES_DAYS.DAY"
    FROM "shop"."days"
  ),
  "menura_3_join" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "INVOICE_ID",
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."INVOICE_DATE" = "menura_2_scan"."INVOICES_DAYS.DAY"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "INVOICE_ID",
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY toDate32(toStartOfMonth("INVOICES_DAYS.DAY")), "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("INVOICES_DAYS.DAY")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_2_component_1",
      accurateCast(coalesce(count("INVOICE_ID"), 0), 'Nullable(Int64)') AS "metric_3_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "refund_date" AS "REFUND_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."refunds"
  ),
  "menura_7_scan" AS (
    SELECT
      "day" AS "REFUNDS_DAYS.DAY"
    FROM "shop"."days"
  ),
  "menura_8_join" AS (
    SELECT
      "AMOUNT",
      "REFUND_DATE",
      "menura.row_identity",
      "REFUNDS_DAYS.DAY"
    FROM "menura_6_scan"
    LEFT JOIN "menura_7_scan" ON "menura_6_scan"."REFUND_DATE" = "menura_7_scan"."REFUNDS_DAYS.DAY"
  ),
  "menura_9_deduplicate" AS (
    SELECT
      "AMOUNT",
      "REFUND_DATE",
      "menura.row_identity",
      "REFUNDS_DAYS.DAY"
    FROM "menura_8_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY toDate32(toStartOfMonth("REFUNDS_DAYS.DAY")), "menura.row_identity") = 1
  ),
  "menura_10_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("REFUNDS_DAYS.DAY")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_9_deduplicate"
    GROUP BY 1
  ),
  "menura_11_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      "metric_3_component_1",
      TRUE AS "menura.present"
    FROM "menura_5_aggregate"
  ),
  "menura_12_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_10_aggregate"
  ),
  "menura_13_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_5_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_10_aggregate"
  ),
  "menura_14_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_3_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_3_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1"
    FROM "menura_13_keys" AS "menura_keys"
    LEFT JOIN "menura_11_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_12_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_15_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."invoices"
  ),
  "menura_16_scan" AS (
    SELECT
      "day" AS "INVOICES_DAYS.DAY"
    FROM "shop"."days"
  ),
  "menura_17_join" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_15_scan"
    LEFT JOIN "menura_16_scan" ON "menura_15_scan"."INVOICE_DATE" = "menura_16_scan"."INVOICES_DAYS.DAY"
  ),
  "menura_18_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."INVOICES_DAYS.DAY" AS "INVOICES_DAYS.DAY",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_17_join" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_14_stitch" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICES_DAYS.DAY" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICES_DAYS.DAY")), "menura_keys"."menura_key_start") BETWEEN 0 AND 1
  ),
  "menura_19_deduplicate" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_DAYS.DAY",
      "menura.period"
    FROM "menura_18_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY toDate32(toStartOfMonth("menura.period")), "menura.row_identity") = 1
  ),
  "menura_20_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_19_deduplicate"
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
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_14_stitch" AS "menura_result"
    LEFT JOIN "menura_21_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_23_scan" AS (
    SELECT
      "invoice_date" AS "INVOICE_DATE",
      "invoice_id" AS "INVOICE_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."invoices"
  ),
  "menura_24_scan" AS (
    SELECT
      "day" AS "INVOICES_DAYS.DAY"
    FROM "shop"."days"
  ),
  "menura_25_join" AS (
    SELECT
      "INVOICE_DATE",
      "INVOICE_ID",
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_23_scan"
    LEFT JOIN "menura_24_scan" ON "menura_23_scan"."INVOICE_DATE" = "menura_24_scan"."INVOICES_DAYS.DAY"
  ),
  "menura_26_window" AS (
    SELECT
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_rows"."INVOICE_ID" AS "INVOICE_ID",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."INVOICES_DAYS.DAY" AS "INVOICES_DAYS.DAY",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_25_join" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_14_stitch" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICES_DAYS.DAY" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICES_DAYS.DAY")), "menura_keys"."menura_key_start") BETWEEN 0 AND 1
  ),
  "menura_27_deduplicate" AS (
    SELECT
      "INVOICE_DATE",
      "INVOICE_ID",
      "menura.row_identity",
      "INVOICES_DAYS.DAY",
      "menura.period"
    FROM "menura_26_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY toDate32(toStartOfMonth("menura.period")), "menura.row_identity") = 1
  ),
  "menura_28_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(coalesce(count("INVOICE_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_27_deduplicate"
    GROUP BY 1
  ),
  "menura_29_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_28_aggregate"
  ),
  "menura_30_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."context_1_component_1" AS "context_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "context_2_component_1"
    FROM "menura_22_lookup" AS "menura_result"
    LEFT JOIN "menura_29_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_31_project" AS (
    SELECT
      "dimension_1" AS "day",
      "metric_1_component_1" AS "refunded",
      "context_1_component_1" AS "billed_trailing",
      "context_2_component_1" AS "invoices_trailing"
    FROM "menura_30_lookup"
  )
SELECT
  "day",
  "refunded",
  "billed_trailing",
  "invoices_trailing"
FROM "menura_31_project"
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