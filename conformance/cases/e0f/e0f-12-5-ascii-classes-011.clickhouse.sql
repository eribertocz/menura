WITH
  "menura_1_scan" AS (
    SELECT
      CAST(match("name", concat('(?-s)', '\\d')) AS Nullable(Bool)) AS "DECIMAL_DIGIT",
      CAST(match("name", concat('(?-s)', '(?i)é')) AS Nullable(Bool)) AS "FOLDED_E_ACUTE",
      "text_id" AS "TEXT_ID",
      CAST(match("name", concat('(?-s)', '\\w')) AS Nullable(Bool)) AS "WORD_CHARACTER"
    FROM "shop"."texts"
  ),
  "menura_2_filter" AS (
    SELECT
      "DECIMAL_DIGIT",
      "FOLDED_E_ACUTE",
      "TEXT_ID",
      "WORD_CHARACTER"
    FROM "menura_1_scan"
    WHERE "TEXT_ID" = {p1:Int64} OR "TEXT_ID" = {p2:Int64} OR "TEXT_ID" = {p3:Int64} OR "TEXT_ID" = {p4:Int64}
  ),
  "menura_3_aggregate" AS (
    SELECT
      "TEXT_ID" AS "dimension_1",
      "WORD_CHARACTER" AS "dimension_2",
      "DECIMAL_DIGIT" AS "dimension_3",
      "FOLDED_E_ACUTE" AS "dimension_4",
      accurateCast(coalesce(count("TEXT_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2, 3, 4
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "text_id",
      "dimension_2" AS "word_character",
      "dimension_3" AS "decimal_digit",
      "dimension_4" AS "folded_e_acute",
      "metric_1_component_1" AS "text_count"
    FROM "menura_3_aggregate"
  )
SELECT
  "text_id",
  "word_character",
  "decimal_digit",
  "folded_e_acute",
  "text_count"
FROM "menura_4_project"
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