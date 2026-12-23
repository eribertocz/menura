WITH
  "menura_1_scan" AS (
    SELECT
      "region" AS "REGION",
      "sale_id" AS "SALE_ID"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "REGION",
      "SALE_ID"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      CAST(COUNT("SALE_ID") AS BIGINT) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "menura_output_1",
      "metric_1_component_1" AS "menura_output_2"
    FROM "menura_3_aggregate"
  )
SELECT
  "menura_output_1" AS "Region",
  "menura_output_2" AS "REGION"
FROM "menura_4_project"