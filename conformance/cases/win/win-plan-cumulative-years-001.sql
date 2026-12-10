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
      CAST(date_trunc('month', "INVOICE_DATE") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_2_component_1",
      CAST(COUNT("INVOICE_ID") AS BIGINT) AS "metric_3_component_1"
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
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_5_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)))) >= 0
  ),
  "menura_7_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1"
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
    LEFT JOIN "menura_8_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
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
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_11_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)))) >= 0
  ),
  "menura_13_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(COUNT("INVOICE_ID") AS BIGINT) AS "metric_1_component_1"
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
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE CAST(0 AS BIGINT) END AS "context_2_component_1"
    FROM "menura_9_lookup" AS "menura_result"
    LEFT JOIN "menura_14_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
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