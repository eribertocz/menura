WITH
  "menura_1_scan" AS (
    SELECT
      CAST(match("name", concat('(?-s)', '(?s)a.b')) AS Nullable(Bool)) AS "DOT_ALL",
      CAST(match("name", concat('(?-s)', 'a.b')) AS Nullable(Bool)) AS "DOT_DEFAULT",
      "text_id" AS "TEXT_ID"
    FROM "shop"."texts"
  ),
  "menura_2_filter" AS (
    SELECT
      "DOT_ALL",
      "DOT_DEFAULT",
      "TEXT_ID"
    FROM "menura_1_scan"
    WHERE "TEXT_ID" = {p1:Int64} OR "TEXT_ID" = {p2:Int64}
  ),
  "menura_3_aggregate" AS (
    SELECT
      "TEXT_ID" AS "dimension_1",
      "DOT_DEFAULT" AS "dimension_2",
      "DOT_ALL" AS "dimension_3",
      accurateCast(coalesce(count("TEXT_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2, 3
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "text_id",
      "dimension_2" AS "dot_default",
      "dimension_3" AS "dot_all",
      "metric_1_component_1" AS "text_count"
    FROM "menura_3_aggregate"
  )
SELECT
  "text_id",
  "dot_default",
  "dot_all",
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