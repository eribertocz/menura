WITH
  "menura_1_scan" AS (
    SELECT
      "account_id" AS "ACCOUNT_ID",
      "amount" AS "AMOUNT",
      "order_date" AS "ORDER_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "account_id" AS "A.ACCOUNT_ID",
      "region" AS "A.REGION"
    FROM "shop"."accounts"
  ),
  "menura_3_join" AS (
    SELECT
      "ACCOUNT_ID",
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_4_project" AS (
    SELECT
      "ACCOUNT_ID" AS "ACCOUNT_ID",
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "menura.row_identity" AS "menura.row_identity",
      "A.ACCOUNT_ID" AS "A.ACCOUNT_ID",
      "A.REGION" AS "A.REGION",
      CAST(toDate32(toStartOfMonth("ORDER_DATE")) AS Nullable(Date32)) AS "menura.dimension_1"
    FROM "menura_3_join"
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "AMOUNT",
      "A.REGION",
      "menura.dimension_1"
    FROM "menura_4_project"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.dimension_1", "A.REGION", "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      "A.REGION" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_2_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_3_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_7_scan" AS (
    SELECT
      "account_id" AS "ACCOUNT_ID",
      "amount" AS "AMOUNT",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_8_aggregate" AS (
    SELECT
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_7_scan"
  ),
  "menura_9_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_8_aggregate"
  ),
  "menura_10_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."dimension_2" AS "dimension_2",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_6_aggregate" AS "menura_result"
    LEFT JOIN "menura_9_present" AS "menura_context" ON TRUE
  ),
  "menura_11_join" AS (
    SELECT
      "ACCOUNT_ID",
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_12_project" AS (
    SELECT
      "ACCOUNT_ID" AS "ACCOUNT_ID",
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "menura.row_identity" AS "menura.row_identity",
      "A.ACCOUNT_ID" AS "A.ACCOUNT_ID",
      "A.REGION" AS "A.REGION",
      CAST(toDate32(toStartOfMonth("ORDER_DATE")) AS Nullable(Date32)) AS "menura.dimension_1"
    FROM "menura_11_join"
  ),
  "menura_13_window" AS (
    SELECT
      "menura_rows"."ACCOUNT_ID" AS "ACCOUNT_ID",
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."ORDER_DATE" AS "ORDER_DATE",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."A.ACCOUNT_ID" AS "A.ACCOUNT_ID",
      "menura_rows"."A.REGION" AS "A.REGION",
      "menura_rows"."menura.dimension_1" AS "menura.dimension_1",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_12_project" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_6_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."ORDER_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."ORDER_DATE")), "menura_keys"."menura_key_start") BETWEEN 0 AND 1
  ),
  "menura_14_deduplicate" AS (
    SELECT
      "AMOUNT",
      "A.REGION",
      "menura.period"
    FROM "menura_13_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY toDate32(toStartOfMonth("menura.period")), "A.REGION", "menura.row_identity") = 1
  ),
  "menura_15_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      "A.REGION" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_14_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_16_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_15_aggregate"
  ),
  "menura_17_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."dimension_2" AS "dimension_2",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      "menura_result"."metric_3_component_1" AS "metric_3_component_1",
      "menura_result"."context_1_component_1" AS "context_1_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_2_component_1"
    FROM "menura_10_lookup" AS "menura_result"
    LEFT JOIN "menura_16_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1") AND isNotDistinctFrom("menura_result"."dimension_2", "menura_context"."dimension_2")
  ),
  "menura_18_project" AS (
    SELECT
      "dimension_1" AS "month",
      "dimension_2" AS "region",
      "metric_1_component_1" AS "sales",
      CAST(CASE WHEN toFloat64("context_1_component_1") = 0 THEN NULL ELSE toFloat64("metric_2_component_1") / toFloat64("context_1_component_1") END AS Nullable(Float64)) AS "share",
      "context_2_component_1" AS "trailing"
    FROM "menura_17_lookup"
  ),
  "menura_19_sort" AS (
    SELECT
      "month",
      "region",
      "sales",
      "share",
      "trailing"
    FROM "menura_18_project"
    ORDER BY "region" ASC NULLS LAST, "month" ASC NULLS LAST
  )
SELECT
  "month",
  "region",
  "sales",
  "share",
  "trailing"
FROM "menura_19_sort"
ORDER BY "region" ASC NULLS LAST, "month" ASC NULLS LAST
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