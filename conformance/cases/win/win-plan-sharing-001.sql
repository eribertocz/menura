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
    WHERE ("INVOICE_DATE" >= CAST($1 AS DATE)) AND ("INVOICE_DATE" <= CAST($2 AS DATE))
  ),
  "menura_4_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "INVOICE_DATE") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_2_component_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_3_component_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_4_component_1"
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
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_6_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_4_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)))) BETWEEN 0 AND 2
  ),
  "menura_8_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1"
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
    LEFT JOIN "menura_9_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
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
    WHERE ("INVOICE_DATE" >= CAST($1 AS DATE)) AND ("INVOICE_DATE" <= CAST($2 AS DATE))
  ),
  "menura_14_aggregate" AS (
    SELECT
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1"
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
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_18_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_4_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."INVOICE_DATE" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."INVOICE_DATE") AS DATE)))) >= 0
  ),
  "menura_20_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("BILLED") AS HUGEINT) AS "metric_1_component_1"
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
    LEFT JOIN "menura_21_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
  ),
  "menura_23_project" AS (
    SELECT
      "dimension_1" AS "invoice_date",
      "context_1_component_1" AS "billed_trailing",
      CAST(CASE WHEN CAST("context_2_component_1" AS DOUBLE) = 0 THEN NULL ELSE CAST("metric_2_component_1" AS DOUBLE) / CAST("context_2_component_1" AS DOUBLE) END AS DOUBLE) AS "billed_share",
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