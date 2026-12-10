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
  "menura_3_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "INVOICE_ID"
    FROM "menura_2_filter"
    WHERE ("INVOICE_DATE" >= CAST($1 AS DATE)) AND ("INVOICE_DATE" <= CAST($2 AS DATE))
  ),
  "menura_4_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "INVOICE_DATE") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1",
      CAST(COUNT("INVOICE_ID") AS BIGINT) AS "metric_1_component_2",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_2_component_1",
      CAST(COUNT("INVOICE_ID") AS BIGINT) AS "metric_2_component_2"
    FROM "menura_3_filter"
    GROUP BY 1
  ),
  "menura_5_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE",
      "invoice_id" AS "INVOICE_ID"
    FROM "shop"."invoices"
  ),
  "menura_6_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE",
      "INVOICE_ID"
    FROM "menura_5_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_7_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_rows"."INVOICE_ID" AS "INVOICE_ID",
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_6_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_4_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)))) BETWEEN 0 AND 2
  ),
  "menura_8_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1",
      CAST(COUNT("INVOICE_ID") AS BIGINT) AS "metric_1_component_2"
    FROM "menura_7_window"
    GROUP BY 1
  ),
  "menura_9_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      "metric_1_component_2",
      TRUE AS "menura.present"
    FROM "menura_8_aggregate"
  ),
  "menura_10_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_1_component_2" AS "metric_1_component_2",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_2_component_2" AS "metric_2_component_2",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_2" ELSE CAST(0 AS BIGINT) END AS "context_1_component_2"
    FROM "menura_4_aggregate" AS "menura_result"
    LEFT JOIN "menura_9_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_1_component_2" AS "metric_1_component_2",
      "metric_2_component_1" AS "metric_2_component_1",
      "metric_2_component_2" AS "metric_2_component_2",
      "context_1_component_1" AS "context_1_component_1",
      "context_1_component_2" AS "context_1_component_2",
      CAST(CASE WHEN CAST("metric_2_component_2" AS DOUBLE) = 0 THEN NULL ELSE CAST("metric_2_component_1" AS DOUBLE) / CAST("metric_2_component_2" AS DOUBLE) END AS DOUBLE) AS "metric_2_input_1",
      CAST(CASE WHEN CAST("context_1_component_2" AS DOUBLE) = 0 THEN NULL ELSE CAST("context_1_component_1" AS DOUBLE) / CAST("context_1_component_2" AS DOUBLE) END AS DOUBLE) AS "metric_2_input_2"
    FROM "menura_10_lookup"
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "invoice_date",
      CAST(CASE WHEN CAST("metric_1_component_2" AS DOUBLE) = 0 THEN NULL ELSE CAST("metric_1_component_1" AS DOUBLE) / CAST("metric_1_component_2" AS DOUBLE) END AS DOUBLE) AS "average_bill",
      "metric_2_input_2" AS "average_bill_trailing"
    FROM "menura_11_project"
  )
SELECT
  "invoice_date",
  "average_bill",
  "average_bill_trailing"
FROM "menura_12_project"