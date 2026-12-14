WITH
  "menura_1_scan" AS (
    SELECT
      "player" AS "PLAYER",
      "score" AS "SCORE"
    FROM "shop"."scores"
  ),
  "menura_2_aggregate" AS (
    SELECT
      "SCORE" AS "dimension_1",
      "PLAYER" AS "dimension_2"
    FROM "menura_1_scan"
    GROUP BY 1, 2
  ),
  "menura_3_project" AS (
    SELECT
      "dimension_1" AS "score",
      "dimension_2" AS "player"
    FROM "menura_2_aggregate"
  ),
  "menura_4_rank" AS (
    SELECT
      "score",
      "player",
      CAST(RANK() OVER (PARTITION BY "score" ORDER BY "player" ASC NULLS LAST) AS BIGINT) AS "position"
    FROM "menura_3_project"
  )
SELECT
  "score",
  "player",
  "position"
FROM "menura_4_rank"