WITH
  "menura_1_scan" AS (
    SELECT
      "player" AS "PLAYER",
      "score" AS "SCORE"
    FROM "shop"."scores"
  ),
  "menura_2_aggregate" AS (
    SELECT
      "PLAYER" AS "dimension_1",
      CAST(MAX("SCORE") AS DOUBLE) AS "metric_1_component_1"
    FROM "menura_1_scan"
    GROUP BY 1
  ),
  "menura_3_project" AS (
    SELECT
      "dimension_1" AS "player",
      "metric_1_component_1" AS "best_score"
    FROM "menura_2_aggregate"
  ),
  "menura_4_rank" AS (
    SELECT
      "player",
      "best_score",
      CAST(RANK() OVER (ORDER BY "best_score" DESC NULLS LAST) AS BIGINT) AS "position"
    FROM "menura_3_project"
  )
SELECT
  "player",
  "best_score",
  "position"
FROM "menura_4_rank"