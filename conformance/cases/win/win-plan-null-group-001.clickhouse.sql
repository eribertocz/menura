WITH
  "menura_1_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "customer_id" AS "CUSTOMER_ID",
      "invoice_date" AS "INVOICE_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."invoices"
  ),
  "menura_2_filter" AS (
    SELECT
      "BILLED",
      "CUSTOMER_ID",
      "INVOICE_DATE",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "customer_id" AS "INVOICES_CUSTOMERS.CUSTOMER_ID",
      "region" AS "INVOICES_CUSTOMERS.REGION"
    FROM "shop"."customers"
  ),
  "menura_4_join" AS (
    SELECT
      "BILLED",
      "CUSTOMER_ID",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_CUSTOMERS.CUSTOMER_ID",
      "INVOICES_CUSTOMERS.REGION"
    FROM "menura_2_filter"
    LEFT JOIN "menura_3_scan" ON "menura_2_filter"."CUSTOMER_ID" = "menura_3_scan"."INVOICES_CUSTOMERS.CUSTOMER_ID"
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "BILLED",
      "CUSTOMER_ID",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_CUSTOMERS.CUSTOMER_ID",
      "INVOICES_CUSTOMERS.REGION"
    FROM "menura_4_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "INVOICES_CUSTOMERS.REGION", toDate32(toStartOfMonth("INVOICE_DATE")), "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "INVOICES_CUSTOMERS.REGION" AS "dimension_1",
      toDate32(toStartOfMonth("INVOICE_DATE")) AS "dimension_2",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_7_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "customer_id" AS "CUSTOMER_ID",
      "invoice_date" AS "INVOICE_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."invoices"
  ),
  "menura_8_filter" AS (
    SELECT
      "BILLED",
      "CUSTOMER_ID",
      "INVOICE_DATE",
      "menura.row_identity"
    FROM "menura_7_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_9_scan" AS (
    SELECT
      "customer_id" AS "INVOICES_CUSTOMERS.CUSTOMER_ID",
      "region" AS "INVOICES_CUSTOMERS.REGION"
    FROM "shop"."customers"
  ),
  "menura_10_join" AS (
    SELECT
      "BILLED",
      "CUSTOMER_ID",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_CUSTOMERS.CUSTOMER_ID",
      "INVOICES_CUSTOMERS.REGION"
    FROM "menura_8_filter"
    LEFT JOIN "menura_9_scan" ON "menura_8_filter"."CUSTOMER_ID" = "menura_9_scan"."INVOICES_CUSTOMERS.CUSTOMER_ID"
  ),
  "menura_11_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."INVOICES_CUSTOMERS.CUSTOMER_ID" AS "INVOICES_CUSTOMERS.CUSTOMER_ID",
      "menura_rows"."INVOICES_CUSTOMERS.REGION" AS "INVOICES_CUSTOMERS.REGION",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_10_join" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_2" AS "menura_key", toDate32(toStartOfMonth("dimension_2")) AS "menura_key_start" FROM "menura_6_aggregate" WHERE "dimension_2" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."INVOICE_DATE")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "BILLED",
      "CUSTOMER_ID",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_CUSTOMERS.CUSTOMER_ID",
      "INVOICES_CUSTOMERS.REGION",
      "menura.period"
    FROM "menura_11_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "INVOICES_CUSTOMERS.REGION", toDate32(toStartOfMonth("menura.period")), "menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      "INVOICES_CUSTOMERS.REGION" AS "dimension_1",
      toDate32(toStartOfMonth("menura.period")) AS "dimension_2",
      accurateCast(sumOrNull(toInt256("BILLED")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_12_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_14_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_15_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."dimension_2" AS "dimension_2",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_6_aggregate" AS "menura_result"
    LEFT JOIN "menura_14_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1") AND isNotDistinctFrom("menura_result"."dimension_2", "menura_context"."dimension_2")
  ),
  "menura_16_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "invoice_date",
      "metric_1_component_1" AS "billed",
      "context_1_component_1" AS "billed_running"
    FROM "menura_15_lookup"
  )
SELECT
  "region",
  "invoice_date",
  "billed",
  "billed_running"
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