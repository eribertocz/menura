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
    WHERE "INVOICE_DATE" >= CAST($1 AS DATE)
  ),
  "menura_4_project" AS (
    SELECT
      "BILLED" AS "BILLED",
      "INVOICE_DATE" AS "INVOICE_DATE",
      CAST(CAST(date_trunc('month', "INVOICE_DATE") AS DATE) AS DATE) AS "menura.dimension_1"
    FROM "menura_3_filter"
  ),
  "menura_5_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_4_project"
    GROUP BY 1
  ),
  "menura_6_scan" AS (
    SELECT
      "billed" AS "BILLED",
      "invoice_date" AS "INVOICE_DATE"
    FROM "shop"."invoices"
  ),
  "menura_7_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_6_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_8_filter" AS (
    SELECT
      "BILLED",
      "INVOICE_DATE"
    FROM "menura_7_filter"
    WHERE "INVOICE_DATE" >= CAST($1 AS DATE)
  ),
  "menura_9_project" AS (
    SELECT
      "BILLED" AS "BILLED",
      "INVOICE_DATE" AS "INVOICE_DATE",
      CAST(CAST(date_trunc('month', "INVOICE_DATE") AS DATE) AS DATE) AS "menura.dimension_1"
    FROM "menura_8_filter"
  ),
  "menura_10_window" AS (
    SELECT
      "menura_rows"."BILLED" AS "BILLED",
      "menura_rows"."INVOICE_DATE" AS "INVOICE_DATE",
      "menura_rows"."menura.dimension_1" AS "menura.dimension_1",
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_9_project" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_5_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)))) BETWEEN 0 AND 2
  ),
  "menura_11_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_10_window"
    GROUP BY 1
  ),
  "menura_12_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_11_aggregate"
  ),
  "menura_13_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_5_aggregate" AS "menura_result"
    LEFT JOIN "menura_12_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "invoice_month",
      "metric_1_component_1" AS "billed",
      "context_1_component_1" AS "billed_trailing"
    FROM "menura_13_lookup"
  )
SELECT
  "invoice_month",
  "billed",
  "billed_trailing"
FROM "menura_14_project"