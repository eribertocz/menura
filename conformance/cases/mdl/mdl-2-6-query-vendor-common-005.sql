WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "region" AS "REGION"
    FROM "main"."orders"
  ),
  "menura_2_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_1_scan"
    GROUP BY 1
  ),
  "menura_3_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "total_amount"
    FROM "menura_2_aggregate"
  ),
  "menura_4_sort" AS (
    SELECT
      "region",
      "total_amount"
    FROM "menura_3_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "total_amount"
FROM "menura_4_sort"
ORDER BY "region" ASC NULLS LAST