WITH
  "menura_1_scan" AS (
    SELECT
      "account_id" AS "ACCOUNT_ID",
      "amount" AS "AMOUNT",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "account_id" AS "A.ACCOUNT_ID",
      "branch" AS "A.BRANCH",
      "region" AS "A.REGION"
    FROM "shop"."accounts"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "A.BRANCH",
      "A.REGION"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON "ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "AMOUNT",
      "A.BRANCH",
      "A.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "A.REGION", "A.BRANCH", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "A.REGION" AS "dimension_1",
      "A.BRANCH" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_6_scan" AS (
    SELECT
      "account_id" AS "A.ACCOUNT_ID",
      "region" AS "A.REGION"
    FROM "shop"."accounts"
  ),
  "menura_7_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "A.REGION"
    FROM "menura_1_scan"
    INNER JOIN "menura_6_scan" ON "ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_8_deduplicate" AS (
    SELECT
      "AMOUNT",
      "A.REGION"
    FROM "menura_7_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "A.REGION", "menura.row_identity") = 1
  ),
  "menura_9_aggregate" AS (
    SELECT
      "A.REGION" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_8_deduplicate"
    GROUP BY 1
  ),
  "menura_10_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_9_aggregate"
  ),
  "menura_11_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."dimension_2" AS "dimension_2",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE NULL END AS "context_1_component_1"
    FROM "menura_5_aggregate" AS "menura_result"
    LEFT JOIN "menura_10_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1")
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "branch",
      "metric_1_component_1" AS "sales",
      CAST(CASE WHEN toFloat64("context_1_component_1") = 0 THEN NULL ELSE toFloat64("metric_2_component_1") / toFloat64("context_1_component_1") END AS Nullable(Float64)) AS "share"
    FROM "menura_11_lookup"
  ),
  "menura_13_sort" AS (
    SELECT
      "region",
      "branch",
      "sales",
      "share"
    FROM "menura_12_project"
    ORDER BY "region" ASC NULLS LAST, "branch" ASC NULLS LAST
  )
SELECT
  "region",
  "branch",
  "sales",
  "share"
FROM "menura_13_sort"
ORDER BY "region" ASC NULLS LAST, "branch" ASC NULLS LAST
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