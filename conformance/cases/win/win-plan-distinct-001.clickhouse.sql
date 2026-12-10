WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_2_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "INVOICE_DATE"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "INVOICE_DATE"
    FROM "menura_2_filter"
    WHERE ("INVOICE_DATE" >= {p1:Date32}) AND ("INVOICE_DATE" <= {p2:Date32})
  ),
  "menura_4_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("INVOICE_DATE")) AS "dimension_1",
      accurateCast(coalesce(count(DISTINCT toInt256("CUSTOMER_ID")), 0), 'Nullable(Int64)') AS "metric_1_component_1",
      accurateCast(coalesce(count(DISTINCT toInt256("CUSTOMER_ID")), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_3_filter"
    GROUP BY 1
  ),
  "menura_5_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_6_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "INVOICE_DATE"
    FROM "menura_5_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_7_window" AS (
    SELECT
      "menura_rows"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_6_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_4_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICE_DATE")), "menura_keys"."menura_key_start") BETWEEN 0 AND 2
  ),
  "menura_8_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(coalesce(count(DISTINCT toInt256("CUSTOMER_ID")), 0), 'Nullable(Int64)') AS "metric_1_component_1"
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
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "context_1_component_1"
    FROM "menura_4_aggregate" AS "menura_result"
    LEFT JOIN "menura_9_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "invoice_date",
      "metric_1_component_1" AS "buyer_count",
      "context_1_component_1" AS "buyers_trailing"
    FROM "menura_10_lookup"
  )
SELECT
  "invoice_date",
  "buyer_count",
  "buyers_trailing"
FROM "menura_11_project"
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