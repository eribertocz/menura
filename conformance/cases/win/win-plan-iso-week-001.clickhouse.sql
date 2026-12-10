WITH
  "menura_1_scan" AS (
    SELECT
      "visited_at" AS "VISITED_AT",
      "visit_id" AS "VISIT_ID"
    FROM "shop"."visits"
  ),
  "menura_2_aggregate" AS (
    SELECT
      toTimeZone(toDateTime64(toMonday("VISITED_AT", {p1:String}), 6, {p1:String}), 'UTC') AS "dimension_1",
      accurateCast(coalesce(count("VISIT_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1",
      accurateCast(coalesce(count("VISIT_ID"), 0), 'Nullable(Int64)') AS "metric_2_component_1",
      accurateCast(coalesce(count("VISIT_ID"), 0), 'Nullable(Int64)') AS "metric_3_component_1"
    FROM "menura_1_scan"
    GROUP BY 1
  ),
  "menura_3_scan" AS (
    SELECT
      "visited_at" AS "VISITED_AT",
      "visit_id" AS "VISIT_ID"
    FROM "shop"."visits"
  ),
  "menura_4_window" AS (
    SELECT
      "menura_rows"."VISITED_AT" AS "VISITED_AT",
      "menura_rows"."VISIT_ID" AS "VISIT_ID",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_3_scan" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toMonday(toDate32("dimension_1", {p1:String}))) AS "menura_key_start" FROM "menura_2_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."VISITED_AT" IS NOT NULL AND intDiv(dateDiff('day', toMonday(toDate32(toMonday(toDate32("menura_rows"."VISITED_AT", {p1:String})))), toMonday("menura_keys"."menura_key_start")), 7) BETWEEN 0 AND 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      toTimeZone(toDateTime64(toMonday("menura.period", {p1:String}), 6, {p1:String}), 'UTC') AS "dimension_1",
      accurateCast(coalesce(count("VISIT_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_4_window"
    GROUP BY 1
  ),
  "menura_6_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_5_aggregate"
  ),
  "menura_7_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "context_1_component_1"
    FROM "menura_2_aggregate" AS "menura_result"
    LEFT JOIN "menura_6_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_8_scan" AS (
    SELECT
      "visited_at" AS "VISITED_AT",
      "visit_id" AS "VISIT_ID"
    FROM "shop"."visits"
  ),
  "menura_9_window" AS (
    SELECT
      "menura_rows"."VISITED_AT" AS "VISITED_AT",
      "menura_rows"."VISIT_ID" AS "VISIT_ID",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_8_scan" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toMonday(toDate32("dimension_1", {p1:String}))) AS "menura_key_start" FROM "menura_2_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."VISITED_AT" IS NOT NULL AND intDiv(dateDiff('day', toMonday(toDate32(toMonday(toDate32("menura_rows"."VISITED_AT", {p1:String})))), toMonday("menura_keys"."menura_key_start")), 7) >= 0
  ),
  "menura_10_aggregate" AS (
    SELECT
      toTimeZone(toDateTime64(toMonday("menura.period", {p1:String}), 6, {p1:String}), 'UTC') AS "dimension_1",
      accurateCast(coalesce(count("VISIT_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_9_window"
    GROUP BY 1
  ),
  "menura_11_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_10_aggregate"
  ),
  "menura_12_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."context_1_component_1" AS "context_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "context_2_component_1"
    FROM "menura_7_lookup" AS "menura_result"
    LEFT JOIN "menura_11_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_13_project" AS (
    SELECT
      "dimension_1" AS "visited_at",
      "metric_1_component_1" AS "visit_count",
      "context_1_component_1" AS "visits_trailing",
      "context_2_component_1" AS "visits_running"
    FROM "menura_12_lookup"
  )
SELECT
  "visited_at",
  "visit_count",
  "visits_trailing",
  "visits_running"
FROM "menura_13_project"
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