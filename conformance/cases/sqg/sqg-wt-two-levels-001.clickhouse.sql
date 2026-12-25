WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "order_date" AS "ORDER_DATE",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "region" AS "J1.REGION"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE",
      "menura.row_identity",
      "J1.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."J1.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "AMOUNT",
      "ORDER_DATE",
      "J1.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.REGION", toDate32(toStartOfMonth("ORDER_DATE")), "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "J1.REGION" AS "dimension_1",
      toDate32(toStartOfMonth("ORDER_DATE")) AS "dimension_2",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "order_date",
      "metric_1_component_1" AS "sales"
    FROM "menura_5_aggregate"
  ),
  "menura_7_project" AS (
    SELECT
      "region" AS "region",
      "order_date" AS "order_date",
      "sales" AS "sales",
      accurateCast({p1:Int64}, 'Nullable(Int64)') AS "level"
    FROM "menura_6_project"
  ),
  "menura_8_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_9_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "region" AS "J1.REGION"
    FROM "shop"."customers"
  ),
  "menura_10_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.REGION"
    FROM "menura_8_scan"
    LEFT JOIN "menura_9_scan" ON "menura_8_scan"."CUSTOMER_ID" = "menura_9_scan"."J1.CUSTOMER_ID"
  ),
  "menura_11_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.REGION"
    FROM "menura_10_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.REGION", "menura.row_identity") = 1
  ),
  "menura_12_aggregate" AS (
    SELECT
      "J1.REGION" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_11_deduplicate"
    GROUP BY 1
  ),
  "menura_13_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "sales"
    FROM "menura_12_aggregate"
  ),
  "menura_14_project" AS (
    SELECT
      "region" AS "region",
      CAST(NULL AS Nullable(Date32)) AS "order_date",
      "sales" AS "sales",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "level"
    FROM "menura_13_project"
  ),
  "menura_15_scan" AS (
    SELECT
      "amount" AS "AMOUNT"
    FROM "shop"."orders"
  ),
  "menura_16_aggregate" AS (
    SELECT
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_15_scan"
  ),
  "menura_17_project" AS (
    SELECT
      "metric_1_component_1" AS "sales"
    FROM "menura_16_aggregate"
  ),
  "menura_18_project" AS (
    SELECT
      CAST(NULL AS Nullable(String)) AS "region",
      CAST(NULL AS Nullable(Date32)) AS "order_date",
      "sales" AS "sales",
      accurateCast({p3:Int64}, 'Nullable(Int64)') AS "level"
    FROM "menura_17_project"
  ),
  "menura_19_concatenate" AS (
    SELECT
      "region",
      "order_date",
      "sales",
      "level"
    FROM "menura_7_project"
    UNION ALL
    SELECT
      "region",
      "order_date",
      "sales",
      "level"
    FROM "menura_14_project"
    UNION ALL
    SELECT
      "region",
      "order_date",
      "sales",
      "level"
    FROM "menura_18_project"
  ),
  "menura_20_sort" AS (
    SELECT
      "region",
      "order_date",
      "sales",
      "level"
    FROM "menura_19_concatenate"
    ORDER BY "level" ASC NULLS LAST, "region" ASC NULLS LAST, "order_date" ASC NULLS LAST
  )
SELECT
  "region",
  "order_date",
  "sales",
  "level"
FROM "menura_20_sort"
ORDER BY "level" ASC NULLS LAST, "region" ASC NULLS LAST, "order_date" ASC NULLS LAST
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