WITH
  "menura_1_scan" AS (
    SELECT
      "rating" AS "RATING"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "RATING"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      "RATING" AS "dimension_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "rating"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "rating",
      CAST(RANK() OVER (ORDER BY "rating" ASC NULLS LAST) AS BIGINT) AS "lowest"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "rating",
      "lowest"
    FROM "menura_5_rank"
    WHERE "lowest" <= 2
  )
SELECT
  "rating",
  "lowest"
FROM "menura_6_filter"