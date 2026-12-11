WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sold_on" AS "SOLD_ON"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "SOLD_ON"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "SOLD_ON") AS DATE) AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_2_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sold_on" AS "SOLD_ON"
    FROM "shop"."sales"
  ),
  "menura_5_filter" AS (
    SELECT
      "AMOUNT",
      "SOLD_ON"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_window" AS (
    SELECT
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."SOLD_ON" AS "SOLD_ON",
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_5_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura.key", CAST(date_trunc('month', "dimension_1") AS DATE) AS "menura.key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."SOLD_ON" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."SOLD_ON") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."SOLD_ON") AS DATE)))) >= 0
  ),
  "menura_7_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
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
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_3_aggregate" AS "menura_result"
    LEFT JOIN "menura_8_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1"
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "sold_on",
      "metric_1_component_1" AS "revenue",
      "context_1_component_1" AS "revenue_running"
    FROM "menura_9_lookup"
  ),
  "menura_11_rank" AS (
    SELECT
      "sold_on",
      "revenue",
      "revenue_running",
      CAST(RANK() OVER (ORDER BY "revenue" ASC NULLS LAST, "sold_on" DESC NULLS LAST) AS BIGINT) AS "lowest"
    FROM "menura_10_project"
  ),
  "menura_12_filter" AS (
    SELECT
      "sold_on",
      "revenue",
      "revenue_running",
      "lowest"
    FROM "menura_11_rank"
    WHERE "lowest" <= 1
  )
SELECT
  "sold_on",
  "revenue",
  "revenue_running",
  "lowest"
FROM "menura_12_filter"