WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sale_date" AS "SALE_DATE"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "SALE_DATE"
    FROM "menura_1_scan"
    WHERE ("SALE_DATE" >= CAST($1 AS DATE)) AND ("SALE_DATE" <= CAST($2 AS DATE))
  ),
  "menura_3_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "SALE_DATE") AS DATE) AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_2_component_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_3_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sale_date" AS "SALE_DATE"
    FROM "shop"."sales"
  ),
  "menura_5_window" AS (
    SELECT
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."SALE_DATE" AS "SALE_DATE",
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_4_scan" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."SALE_DATE" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."SALE_DATE") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."SALE_DATE") AS DATE)))) BETWEEN 0 AND 2
  ),
  "menura_6_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_5_window"
    GROUP BY 1
  ),
  "menura_7_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_6_aggregate"
  ),
  "menura_8_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_3_aggregate" AS "menura_result"
    LEFT JOIN "menura_7_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
  ),
  "menura_9_project" AS (
    SELECT
      "dimension_1" AS "sale_date",
      "metric_1_component_1" AS "sales_total",
      "context_1_component_1" AS "sales_total_trailing",
      CAST(CASE WHEN CAST(3 AS DOUBLE) = 0 THEN NULL ELSE CAST("context_1_component_1" AS DOUBLE) / CAST(3 AS DOUBLE) END AS DOUBLE) AS "sales_monthly_mean"
    FROM "menura_8_lookup"
  )
SELECT
  "sale_date",
  "sales_total",
  "sales_total_trailing",
  "sales_monthly_mean"
FROM "menura_9_project"