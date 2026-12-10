WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "sale_id" AS "SALE_ID",
      "sold_on" AS "SOLD_ON",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."sales"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "segment" AS "SALE_CUSTOMER.SEGMENT",
      "valid_from" AS "SALE_CUSTOMER.VALID_FROM",
      "valid_to" AS "SALE_CUSTOMER.VALID_TO"
    FROM "shop"."customer_versions"
  ),
  "menura_3_rows" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      ROW_NUMBER() OVER () AS "menura.row"
    FROM "menura_1_scan"
  ),
  "menura_4_versions" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."SALE_ID" AS "SALE_ID",
      "menura_row"."SOLD_ON" AS "SOLD_ON",
      "menura_row"."menura.row_identity" AS "menura.row_identity",
      "menura_row"."menura.row" AS "menura.row",
      "menura_version"."SALE_CUSTOMER.CUSTOMER_ID" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "menura_version"."SALE_CUSTOMER.SEGMENT" AS "SALE_CUSTOMER.SEGMENT",
      "menura_version"."SALE_CUSTOMER.VALID_FROM" AS "SALE_CUSTOMER.VALID_FROM",
      "menura_version"."SALE_CUSTOMER.VALID_TO" AS "SALE_CUSTOMER.VALID_TO",
      CASE WHEN "menura_version"."SALE_CUSTOMER.VALID_FROM" IS NOT NULL AND "menura_version"."SALE_CUSTOMER.VALID_FROM" <= "menura_row"."SOLD_ON" AND ("menura_version"."SALE_CUSTOMER.VALID_TO" IS NULL OR "menura_row"."SOLD_ON" < "menura_version"."SALE_CUSTOMER.VALID_TO") THEN 1 ELSE 0 END AS "menura.covers"
    FROM "menura_3_rows" AS "menura_row"
    LEFT JOIN "menura_2_scan" AS "menura_version" ON "menura_row"."CUSTOMER_ID" = "menura_version"."SALE_CUSTOMER.CUSTOMER_ID"
  ),
  "menura_5_covered" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO",
      "menura.covers",
      MAX("menura.covers") OVER (PARTITION BY "menura.row") AS "menura.covered",
      ROW_NUMBER() OVER (PARTITION BY "menura.row") AS "menura.rank"
    FROM "menura_4_versions"
  ),
  "menura_6_join" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.CUSTOMER_ID" ELSE NULL END AS "SALE_CUSTOMER.CUSTOMER_ID",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.SEGMENT" ELSE NULL END AS "SALE_CUSTOMER.SEGMENT",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.VALID_FROM" ELSE NULL END AS "SALE_CUSTOMER.VALID_FROM",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.VALID_TO" ELSE NULL END AS "SALE_CUSTOMER.VALID_TO"
    FROM "menura_5_covered"
    WHERE "menura.covers" = 1 OR ("menura.covered" = 0 AND "menura.rank" = 1)
  ),
  "menura_7_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO"
    FROM "menura_6_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "SALE_CUSTOMER.SEGMENT", toDate32(toStartOfMonth("SOLD_ON")), "menura.row_identity") = 1
  ),
  "menura_8_aggregate" AS (
    SELECT
      "SALE_CUSTOMER.SEGMENT" AS "dimension_1",
      toDate32(toStartOfMonth("SOLD_ON")) AS "dimension_2",
      accurateCast(coalesce(count("SALE_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1",
      accurateCast(coalesce(count("SALE_ID"), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_7_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_9_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "sale_id" AS "SALE_ID",
      "sold_on" AS "SOLD_ON",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."sales"
  ),
  "menura_10_scan" AS (
    SELECT
      "customer_id" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "segment" AS "SALE_CUSTOMER.SEGMENT",
      "valid_from" AS "SALE_CUSTOMER.VALID_FROM",
      "valid_to" AS "SALE_CUSTOMER.VALID_TO"
    FROM "shop"."customer_versions"
  ),
  "menura_11_rows" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      ROW_NUMBER() OVER () AS "menura.row"
    FROM "menura_9_scan"
  ),
  "menura_12_versions" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."SALE_ID" AS "SALE_ID",
      "menura_row"."SOLD_ON" AS "SOLD_ON",
      "menura_row"."menura.row_identity" AS "menura.row_identity",
      "menura_row"."menura.row" AS "menura.row",
      "menura_version"."SALE_CUSTOMER.CUSTOMER_ID" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "menura_version"."SALE_CUSTOMER.SEGMENT" AS "SALE_CUSTOMER.SEGMENT",
      "menura_version"."SALE_CUSTOMER.VALID_FROM" AS "SALE_CUSTOMER.VALID_FROM",
      "menura_version"."SALE_CUSTOMER.VALID_TO" AS "SALE_CUSTOMER.VALID_TO",
      CASE WHEN "menura_version"."SALE_CUSTOMER.VALID_FROM" IS NOT NULL AND "menura_version"."SALE_CUSTOMER.VALID_FROM" <= "menura_row"."SOLD_ON" AND ("menura_version"."SALE_CUSTOMER.VALID_TO" IS NULL OR "menura_row"."SOLD_ON" < "menura_version"."SALE_CUSTOMER.VALID_TO") THEN 1 ELSE 0 END AS "menura.covers"
    FROM "menura_11_rows" AS "menura_row"
    LEFT JOIN "menura_10_scan" AS "menura_version" ON "menura_row"."CUSTOMER_ID" = "menura_version"."SALE_CUSTOMER.CUSTOMER_ID"
  ),
  "menura_13_covered" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO",
      "menura.covers",
      MAX("menura.covers") OVER (PARTITION BY "menura.row") AS "menura.covered",
      ROW_NUMBER() OVER (PARTITION BY "menura.row") AS "menura.rank"
    FROM "menura_12_versions"
  ),
  "menura_14_join" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.CUSTOMER_ID" ELSE NULL END AS "SALE_CUSTOMER.CUSTOMER_ID",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.SEGMENT" ELSE NULL END AS "SALE_CUSTOMER.SEGMENT",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.VALID_FROM" ELSE NULL END AS "SALE_CUSTOMER.VALID_FROM",
      CASE WHEN "menura.covers" = 1 THEN "SALE_CUSTOMER.VALID_TO" ELSE NULL END AS "SALE_CUSTOMER.VALID_TO"
    FROM "menura_13_covered"
    WHERE "menura.covers" = 1 OR ("menura.covered" = 0 AND "menura.rank" = 1)
  ),
  "menura_15_window" AS (
    SELECT
      "menura_rows"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_rows"."SALE_ID" AS "SALE_ID",
      "menura_rows"."SOLD_ON" AS "SOLD_ON",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."SALE_CUSTOMER.CUSTOMER_ID" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "menura_rows"."SALE_CUSTOMER.SEGMENT" AS "SALE_CUSTOMER.SEGMENT",
      "menura_rows"."SALE_CUSTOMER.VALID_FROM" AS "SALE_CUSTOMER.VALID_FROM",
      "menura_rows"."SALE_CUSTOMER.VALID_TO" AS "SALE_CUSTOMER.VALID_TO",
      "menura_keys"."menura_key" AS "menura.period"
    FROM "menura_14_join" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_2" AS "menura_key", toDate32(toStartOfMonth("dimension_2")) AS "menura_key_start" FROM "menura_8_aggregate" WHERE "dimension_2" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."SOLD_ON" IS NOT NULL AND dateDiff('month', toDate32(toStartOfMonth("menura_rows"."SOLD_ON")), "menura_keys"."menura_key_start") >= 0
  ),
  "menura_16_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO",
      "menura.period"
    FROM "menura_15_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "SALE_CUSTOMER.SEGMENT", toDate32(toStartOfMonth("menura.period")), "menura.row_identity") = 1
  ),
  "menura_17_aggregate" AS (
    SELECT
      "SALE_CUSTOMER.SEGMENT" AS "dimension_1",
      toDate32(toStartOfMonth("menura.period")) AS "dimension_2",
      accurateCast(coalesce(count("SALE_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_16_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_18_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_17_aggregate"
  ),
  "menura_19_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."dimension_2" AS "dimension_2",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "context_1_component_1"
    FROM "menura_8_aggregate" AS "menura_result"
    LEFT JOIN "menura_18_present" AS "menura_context" ON isNotDistinctFrom("menura_result"."dimension_1", "menura_context"."dimension_1") AND isNotDistinctFrom("menura_result"."dimension_2", "menura_context"."dimension_2")
  ),
  "menura_20_project" AS (
    SELECT
      "dimension_1" AS "segment",
      "dimension_2" AS "sold_on",
      "metric_1_component_1" AS "sale_count",
      "context_1_component_1" AS "sale_count_running"
    FROM "menura_19_lookup"
  )
SELECT
  "segment",
  "sold_on",
  "sale_count",
  "sale_count_running"
FROM "menura_20_project"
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