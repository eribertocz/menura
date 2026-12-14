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
      CAST(maxOrNull("SCORE") AS Nullable(Float64)) AS "metric_1_component_1"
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
      accurateCast(rank() OVER (ORDER BY "best_score" IS NULL ASC NULLS LAST, isNaN("best_score") DESC NULLS LAST, if(isNaN("best_score"), 0, "best_score") DESC NULLS LAST), 'Int64') AS "position"
    FROM "menura_3_project"
  )
SELECT
  "player",
  "best_score",
  "position"
FROM "menura_4_rank"
SETTINGS
  join_use_nulls = 1,
  transform_null_in = 0,
  prefer_column_name_to_alias = 1,
  enable_positional_arguments = 1,
  short_circuit_function_evaluation = 'force_enable',
  enable_extended_results_for_datetime_functions = 1,
  aggregate_functions_null_for_empty = 1,
  decimal_check_overflow = 1,
  use_variant_as_common_type = 0