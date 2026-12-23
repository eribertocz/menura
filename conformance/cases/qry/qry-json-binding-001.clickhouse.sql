WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "ORDERS_CUSTOMERS.CUSTOMER_ID",
      "region" AS "ORDERS_CUSTOMERS.REGION"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "ORDERS_CUSTOMERS.CUSTOMER_ID",
      "ORDERS_CUSTOMERS.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."ORDERS_CUSTOMERS.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "ORDERS_CUSTOMERS.CUSTOMER_ID",
      "ORDERS_CUSTOMERS.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "ORDERS_CUSTOMERS.REGION", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "ORDERS_CUSTOMERS.REGION" AS "dimension_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "quantity" AS "QUANTITY",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."order_lines"
  ),
  "menura_7_scan" AS (
    SELECT
      "customer_id" AS "ORDER_LINES_CUSTOMERS.CUSTOMER_ID",
      "region" AS "ORDER_LINES_CUSTOMERS.REGION"
    FROM "shop"."customers"
  ),
  "menura_8_join" AS (
    SELECT
      "CUSTOMER_ID",
      "QUANTITY",
      "menura.row_identity",
      "ORDER_LINES_CUSTOMERS.CUSTOMER_ID",
      "ORDER_LINES_CUSTOMERS.REGION"
    FROM "menura_6_scan"
    LEFT JOIN "menura_7_scan" ON "menura_6_scan"."CUSTOMER_ID" = "menura_7_scan"."ORDER_LINES_CUSTOMERS.CUSTOMER_ID"
  ),
  "menura_9_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "QUANTITY",
      "menura.row_identity",
      "ORDER_LINES_CUSTOMERS.CUSTOMER_ID",
      "ORDER_LINES_CUSTOMERS.REGION"
    FROM "menura_8_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "ORDER_LINES_CUSTOMERS.REGION", "menura.row_identity") = 1
  ),
  "menura_10_aggregate" AS (
    SELECT
      "ORDER_LINES_CUSTOMERS.REGION" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("QUANTITY")), 'Nullable(Int128)') AS "metric_3_component_1"
    FROM "menura_9_deduplicate"
    GROUP BY 1
  ),
  "menura_11_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."returns"
  ),
  "menura_12_scan" AS (
    SELECT
      "customer_id" AS "RETURNS_CUSTOMERS.CUSTOMER_ID",
      "region" AS "RETURNS_CUSTOMERS.REGION"
    FROM "shop"."customers"
  ),
  "menura_13_join" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "RETURNS_CUSTOMERS.CUSTOMER_ID",
      "RETURNS_CUSTOMERS.REGION"
    FROM "menura_11_scan"
    LEFT JOIN "menura_12_scan" ON "menura_11_scan"."CUSTOMER_ID" = "menura_12_scan"."RETURNS_CUSTOMERS.CUSTOMER_ID"
  ),
  "menura_14_deduplicate" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "menura.row_identity",
      "RETURNS_CUSTOMERS.CUSTOMER_ID",
      "RETURNS_CUSTOMERS.REGION"
    FROM "menura_13_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "RETURNS_CUSTOMERS.REGION", "menura.row_identity") = 1
  ),
  "menura_15_aggregate" AS (
    SELECT
      "RETURNS_CUSTOMERS.REGION" AS "dimension_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_14_deduplicate"
    GROUP BY 1
  ),
  "menura_16_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_5_aggregate"
  ),
  "menura_17_present" AS (
    SELECT
      "dimension_1",
      "metric_3_component_1",
      TRUE AS "menura.present"
    FROM "menura_10_aggregate"
  ),
  "menura_18_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_15_aggregate"
  ),
  "menura_19_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_5_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_10_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_15_aggregate"
  ),
  "menura_20_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_3_component_1" ELSE NULL END AS "metric_3_component_1",
      CASE WHEN "menura_branch_3"."menura.present" THEN "menura_branch_3"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_19_keys" AS "menura_keys"
    LEFT JOIN "menura_16_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_17_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
    LEFT JOIN "menura_18_present" AS "menura_branch_3" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_3"."dimension_1")
  ),
  "menura_21_project" AS (
    SELECT
      "dimension_1" AS "customers.region",
      "metric_1_component_1" AS "orders.total_amount",
      "metric_2_component_1" AS "returned",
      "metric_3_component_1" AS """Order Lines"".total"
    FROM "menura_20_stitch"
  )
SELECT
  "customers.region",
  "orders.total_amount",
  "returned",
  """Order Lines"".total"
FROM "menura_21_project"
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