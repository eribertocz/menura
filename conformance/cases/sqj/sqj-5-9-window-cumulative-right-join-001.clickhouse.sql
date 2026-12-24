WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "order_date" AS "ORDER_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "day" AS "C.DAY"
    FROM "shop"."calendar"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "C.DAY"
    FROM "menura_1_scan"
    RIGHT JOIN "menura_2_scan" ON "ORDER_DATE" = "C.DAY"
  ),
  "menura_4_project" AS (
    SELECT
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "menura.row_identity" AS "menura.row_identity",
      "C.DAY" AS "C.DAY",
      CAST(toDate32(toStartOfMonth("C.DAY")) AS Nullable(Date32)) AS "menura.dimension_1"
    FROM "menura_3_join"
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "AMOUNT",
      "menura.dimension_1"
    FROM "menura_4_project"
    WHERE "menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.dimension_1", "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_7_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_4_project"
    GROUP BY 1
  ),
  "menura_8_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_6_aggregate"
  ),
  "menura_9_present" AS (
    SELECT
      "dimension_1",
      TRUE AS "menura.present"
    FROM "menura_7_aggregate"
  ),
  "menura_10_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_6_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_7_aggregate"
  ),
  "menura_11_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_10_keys" AS "menura_keys"
    LEFT JOIN "menura_8_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_9_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_12_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "C.DAY"
    FROM "menura_1_scan"
    RIGHT JOIN "menura_2_scan" ON "ORDER_DATE" = "C.DAY"
  ),
  "menura_13_project" AS (
    SELECT
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "menura.row_identity" AS "menura.row_identity",
      "C.DAY" AS "C.DAY",
      CAST(toDate32(toStartOfMonth("C.DAY")) AS Nullable(Date32)) AS "menura.dimension_1"
    FROM "menura_12_join"
  ),
  "menura_14_window" AS (
    SELECT
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."ORDER_DATE" AS "ORDER_DATE",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."C.DAY" AS "C.DAY",
      "menura_rows"."menura.dimension_1" AS "menura.dimension_1",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_13_project" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_11_stitch" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."C.DAY" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."C.DAY")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_15_deduplicate" AS (
    SELECT
      "AMOUNT",
      "menura.period"
    FROM "menura_14_window"
    WHERE "menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY toDate32(toStartOfMonth("menura.period")), "menura.row_identity") = 1
  ),
  "menura_16_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_15_deduplicate"
    GROUP BY 1
  ),
  "menura_17_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1"
    FROM "menura_4_project"
    GROUP BY 1
  ),
  "menura_18_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_16_aggregate"
  ),
  "menura_19_present" AS (
    SELECT
      "dimension_1",
      TRUE AS "menura.present"
    FROM "menura_17_aggregate"
  ),
  "menura_20_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_16_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_17_aggregate"
  ),
  "menura_21_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1"
    FROM "menura_20_keys" AS "menura_keys"
    LEFT JOIN "menura_18_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_19_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_22_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_21_stitch"
  ),
  "menura_23_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_11_stitch" AS "menura_result"
    LEFT JOIN "menura_22_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_24_project" AS (
    SELECT
      "dimension_1" AS "month",
      "metric_1_component_1" AS "sales",
      "context_1_component_1" AS "running"
    FROM "menura_23_lookup"
  ),
  "menura_25_sort" AS (
    SELECT
      "month",
      "sales",
      "running"
    FROM "menura_24_project"
    ORDER BY "month" ASC NULLS LAST
  )
SELECT
  "month",
  "sales",
  "running"
FROM "menura_25_sort"
ORDER BY "month" ASC NULLS LAST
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