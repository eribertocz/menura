WITH
  "menura_1_scan" AS (
    SELECT
      "channel" AS "CHANNEL",
      "sale_id" AS "SALE_ID",
      "voided" AS "VOIDED"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "CHANNEL",
      "SALE_ID",
      "VOIDED"
    FROM "menura_1_scan"
    WHERE ("CHANNEL" NOT IN (SELECT unnest(CAST($1 AS VARCHAR[])))) AND ("VOIDED" = FALSE)
  ),
  "menura_3_aggregate" AS (
    SELECT
      "CHANNEL" AS "dimension_1",
      CAST(COUNT("SALE_ID") AS BIGINT) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "channel",
      "metric_1_component_1" AS "sale_count"
    FROM "menura_3_aggregate"
  )
SELECT
  "channel",
  "sale_count"
FROM "menura_4_project"