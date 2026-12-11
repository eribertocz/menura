WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sold_on" AS "SOLD_ON"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "SOLD_ON"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("SOLD_ON")) AS "dimension_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "sold_on" AS "SOLD_ON"
    FROM "shop"."sales"
  ),
  "menura_5_filter" AS (
    SELECT
      "AMOUNT",
      "SOLD_ON"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_window" AS (
    SELECT
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."SOLD_ON" AS "SOLD_ON",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_5_filter" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_3_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."SOLD_ON" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."SOLD_ON")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_7_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_6_window"
    GROUP BY 1
  ),
  "menura_8_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_7_aggregate"
  ),
  "menura_9_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_3_aggregate" AS "menura_result"
    LEFT JOIN "menura_8_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "sold_on",
      "metric_1_component_1" AS "revenue",
      "context_1_component_1" AS "revenue_running"
    FROM "menura_9_lookup"
  ),
  "menura_11_rank" AS (
    SELECT
      "sold_on",
      "revenue",
      "revenue_running",
      accurateCast(rank() OVER (ORDER BY "revenue" ASC NULLS LAST, "sold_on" DESC NULLS LAST), 'Int64') AS "lowest"
    FROM "menura_10_project"
  ),
  "menura_12_filter" AS (
    SELECT
      "sold_on",
      "revenue",
      "revenue_running",
      "lowest"
    FROM "menura_11_rank"
    WHERE "lowest" <= toInt64(1)
  )
SELECT
  "sold_on",
  "revenue",
  "revenue_running",
  "lowest"
FROM "menura_12_filter"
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