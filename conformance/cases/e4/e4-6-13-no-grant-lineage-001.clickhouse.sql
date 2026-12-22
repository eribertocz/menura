WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID"
    FROM "shop"."customers"
  ),
  "menura_3_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "segment" AS "SEGMENT"
    FROM "shop"."customers"
  ),
  "menura_4_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "SEGMENT"
    FROM "menura_3_scan"
    WHERE FALSE AND ("SEGMENT" IS NOT NULL)
  ),
  "menura_5_related" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_2_scan"
    GROUP BY 1
  ),
  "menura_6_visible" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_4_filter"
    GROUP BY 1
  ),
  "menura_7_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_1_scan" AS "menura_row"
    JOIN "menura_5_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_6_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_8_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "segment" AS "J1.SEGMENT"
    FROM "shop"."customers"
  ),
  "menura_9_filter" AS (
    SELECT
      "J1.CUSTOMER_ID",
      "J1.SEGMENT"
    FROM "menura_8_scan"
    WHERE FALSE AND ("J1.SEGMENT" IS NOT NULL)
  ),
  "menura_10_join" AS (
    SELECT
      "ORDER_ID",
      "menura.row_identity",
      "J1.SEGMENT"
    FROM "menura_7_semijoin"
    LEFT JOIN "menura_9_filter" ON "menura_7_semijoin"."CUSTOMER_ID" = "menura_9_filter"."J1.CUSTOMER_ID"
  ),
  "menura_11_deduplicate" AS (
    SELECT
      "ORDER_ID",
      "J1.SEGMENT"
    FROM "menura_10_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.SEGMENT", "menura.row_identity") = 1
  ),
  "menura_12_aggregate" AS (
    SELECT
      "J1.SEGMENT" AS "dimension_1",
      accurateCast(coalesce(count("ORDER_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_11_deduplicate"
    GROUP BY 1
  ),
  "menura_13_project" AS (
    SELECT
      "dimension_1" AS "segment",
      "metric_1_component_1" AS "order_count"
    FROM "menura_12_aggregate"
  )
SELECT
  "segment",
  "order_count"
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