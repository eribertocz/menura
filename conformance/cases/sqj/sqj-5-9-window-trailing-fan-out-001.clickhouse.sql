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
    INNER JOIN "menura_2_scan" ON "ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_4_scan" AS (
    SELECT
      "account_id" AS "H.ACCOUNT_ID"
    FROM "shop"."holders"
  ),
  "menura_5_join" AS (
    SELECT
      "ACCOUNT_ID",
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION",
      "H.ACCOUNT_ID"
    FROM "menura_3_join"
    INNER JOIN "menura_4_scan" ON "H.ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_6_project" AS (
    SELECT
      "ACCOUNT_ID" AS "ACCOUNT_ID",
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "menura.row_identity" AS "menura.row_identity",
      "A.ACCOUNT_ID" AS "A.ACCOUNT_ID",
      "A.REGION" AS "A.REGION",
      "H.ACCOUNT_ID" AS "H.ACCOUNT_ID",
      CAST(toDate32(toStartOfMonth("ORDER_DATE")) AS Nullable(Date32)) AS "menura.dimension_1"
    FROM "menura_5_join"
  ),
  "menura_7_deduplicate" AS (
    SELECT
      "AMOUNT",
      "A.REGION",
      "menura.dimension_1"
    FROM "menura_6_project"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.dimension_1", "A.REGION", "menura.row_identity") = 1
  ),
  "menura_8_aggregate" AS (
    SELECT
      "menura.dimension_1" AS "dimension_1",
      "A.REGION" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_7_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_9_join" AS (
    SELECT
      "ACCOUNT_ID",
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION",
      "H.ACCOUNT_ID"
    FROM "menura_3_join"
    INNER JOIN "menura_4_scan" ON "H.ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_10_project" AS (
    SELECT
      "ACCOUNT_ID" AS "ACCOUNT_ID",
      "AMOUNT" AS "AMOUNT",
      "ORDER_DATE" AS "ORDER_DATE",
      "menura.row_identity" AS "menura.row_identity",
      "A.ACCOUNT_ID" AS "A.ACCOUNT_ID",
      "A.REGION" AS "A.REGION",
      "H.ACCOUNT_ID" AS "H.ACCOUNT_ID",
      CAST(toDate32(toStartOfMonth("ORDER_DATE")) AS Nullable(Date32)) AS "menura.dimension_1"
    FROM "menura_9_join"
  ),
  "menura_11_window" AS (
    SELECT
      "menura_rows"."ACCOUNT_ID" AS "ACCOUNT_ID",
      "menura_rows"."AMOUNT" AS "AMOUNT",
      "menura_rows"."ORDER_DATE" AS "ORDER_DATE",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."A.ACCOUNT_ID" AS "A.ACCOUNT_ID",
      "menura_rows"."A.REGION" AS "A.REGION",
      "menura_rows"."H.ACCOUNT_ID" AS "H.ACCOUNT_ID",
      "menura_rows"."menura.dimension_1" AS "menura.dimension_1",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_10_project" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_1" AS "menura_key", toDate32(toStartOfMonth("dimension_1")) AS "menura_key_start" FROM "menura_8_aggregate" WHERE "dimension_1" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."ORDER_DATE" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."ORDER_DATE")), "menura_keys"."menura_key_start") BETWEEN 0 AND 1
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "AMOUNT",
      "A.REGION",
      "menura.period"
    FROM "menura_11_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY toDate32(toStartOfMonth("menura.period")), "A.REGION", "menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      toDate32(toStartOfMonth("menura.period")) AS "dimension_1",
      "A.REGION" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_12_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_14_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_15_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."dimension_2" AS "dimension_2",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_8_aggregate" AS "menura_result"
    LEFT JOIN "menura_14_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1") AND isNotDistinctFrom("menura_result"."dimension_2", "menura_context"."dimension_2")
  ),
  "menura_16_project" AS (
    SELECT
      "dimension_1" AS "month",
      "dimension_2" AS "region",
      "metric_1_component_1" AS "sales",
      "context_1_component_1" AS "trailing"
    FROM "menura_15_lookup"
  ),
  "menura_17_sort" AS (
    SELECT
      "month",
      "region",
      "sales",
      "trailing"
    FROM "menura_16_project"
    ORDER BY "region" ASC NULLS LAST, "month" ASC NULLS LAST
  )
SELECT
  "month",
  "region",
  "sales",
  "trailing"
FROM "menura_17_sort"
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