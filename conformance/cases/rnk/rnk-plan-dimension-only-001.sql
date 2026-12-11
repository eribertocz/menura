WITH
  "menura_1_scan" AS (
    SELECT
      "product" AS "PRODUCT"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "PRODUCT"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      "PRODUCT" AS "dimension_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "product"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "product",
      CAST(RANK() OVER (ORDER BY "product" DESC NULLS LAST) AS BIGINT) AS "position"
    FROM "menura_4_project"
  )
SELECT
  "product",
  "position"
FROM "menura_5_rank"