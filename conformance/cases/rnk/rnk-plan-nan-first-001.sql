WITH
  "menura_1_scan" AS (
    SELECT
      "score" AS "SCORE",
      "team" AS "TEAM"
    FROM "shop"."scores"
  ),
  "menura_2_aggregate" AS (
    SELECT
      "TEAM" AS "dimension_1",
      CAST(MAX("SCORE") AS DOUBLE) AS "metric_1_component_1"
    FROM "menura_1_scan"
    GROUP BY 1
  ),
  "menura_3_project" AS (
    SELECT
      "dimension_1" AS "team",
      "metric_1_component_1" AS "best_score"
    FROM "menura_2_aggregate"
  ),
  "menura_4_rank" AS (
    SELECT
      "team",
      "best_score",
      CAST(RANK() OVER (ORDER BY "best_score" DESC NULLS LAST) AS BIGINT) AS "position"
    FROM "menura_3_project"
  )
SELECT
  "team",
  "best_score",
  "position"
FROM "menura_4_rank"