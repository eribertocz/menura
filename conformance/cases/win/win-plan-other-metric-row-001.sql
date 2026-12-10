WITH
  "menura_1_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE",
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
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."INVOICE_DATE" = "menura_2_scan"."INVOICES_DAYS.DAY"
  ),
  "menura_4_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_3_join"
    WHERE ("INVOICES_DAYS.DAY" >= CAST($1 AS DATE)) AND ("INVOICES_DAYS.DAY" <= CAST($2 AS DATE))
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_4_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY CAST(date_trunc('month', "INVOICES_DAYS.DAY") AS DATE), "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "INVOICES_DAYS.DAY") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_7_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "refund_date" AS "REFUND_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."refunds"
  ),
  "menura_8_scan" AS (
    SELECT
      "day" AS "REFUNDS_DAYS.DAY"
    FROM "shop"."days"
  ),
  "menura_9_join" AS (
    SELECT
      "AMOUNT",
      "REFUND_DATE",
      "menura.row_identity",
      "REFUNDS_DAYS.DAY"
    FROM "menura_7_scan"
    LEFT JOIN "menura_8_scan" ON "menura_7_scan"."REFUND_DATE" = "menura_8_scan"."REFUNDS_DAYS.DAY"
  ),
  "menura_10_filter" AS (
    SELECT
      "AMOUNT",
      "REFUND_DATE",
      "menura.row_identity",
      "REFUNDS_DAYS.DAY"
    FROM "menura_9_join"
    WHERE ("REFUNDS_DAYS.DAY" >= CAST($1 AS DATE)) AND ("REFUNDS_DAYS.DAY" <= CAST($2 AS DATE))
  ),
  "menura_11_deduplicate" AS (
    SELECT
      "AMOUNT",
      "REFUND_DATE",
      "menura.row_identity",
      "REFUNDS_DAYS.DAY"
    FROM "menura_10_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY CAST(date_trunc('month', "REFUNDS_DAYS.DAY") AS DATE), "menura.row_identity") = 1
  ),
  "menura_12_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "REFUNDS_DAYS.DAY") AS DATE) AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_11_deduplicate"
    GROUP BY 1
  ),
  "menura_13_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_6_aggregate"
  ),
  "menura_14_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_12_aggregate"
  ),
  "menura_15_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_6_aggregate"
    UNION
    SELECT
      "dimension_1"
    FROM "menura_12_aggregate"
  ),
  "menura_16_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1"
    FROM "menura_15_keys" AS "menura_keys"
    LEFT JOIN "menura_13_present" AS "menura_branch_1" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_1"."dimension_1"
    LEFT JOIN "menura_14_present" AS "menura_branch_2" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_2"."dimension_1"
  ),
  "menura_17_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."invoices"
  ),
  "menura_18_scan" AS (
    SELECT
      "day" AS "INVOICES_DAYS.DAY"
    FROM "shop"."days"
  ),
  "menura_19_join" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_DAYS.DAY"
    FROM "menura_17_scan"
    LEFT JOIN "menura_18_scan" ON "menura_17_scan"."INVOICE_DATE" = "menura_18_scan"."INVOICES_DAYS.DAY"
  ),
  "menura_20_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."INVOICES_DAYS.DAY" AS "INVOICES_DAYS.DAY",
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_19_join" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_16_stitch" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICES_DAYS.DAY" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."INVOICES_DAYS.DAY") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."INVOICES_DAYS.DAY") AS DATE)))) BETWEEN 0 AND 1
  ),
  "menura_21_deduplicate" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "menura.row_identity",
      "INVOICES_DAYS.DAY",
      "menura.period"
    FROM "menura_20_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY CAST(date_trunc('month', "menura.period") AS DATE), "menura.row_identity") = 1
  ),
  "menura_22_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_21_deduplicate"
    GROUP BY 1
  ),
  "menura_23_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_22_aggregate"
  ),
  "menura_24_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_16_stitch" AS "menura_result"
    LEFT JOIN "menura_23_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
  ),
  "menura_25_project" AS (
    SELECT
      "dimension_1" AS "day",
      "metric_1_component_1" AS "refunded",
      "context_1_component_1" AS "billed_trailing"
    FROM "menura_24_lookup"
  )
SELECT
  "day",
  "refunded",
  "billed_trailing"
FROM "menura_25_project"