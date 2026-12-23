WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      "revenue_sum" AS "REVENUE_SUM"
    FROM "shop"."orders_by_customer_day"
  ),
  "menura_2_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "REVENUE_SUM"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_4_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_5_filter" AS (
    SELECT
      "ID"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_10_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_11_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_9_scan"
    GROUP BY 1
  ),
  "menura_12_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_scan"
    GROUP BY 1
  ),
  "menura_13_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."REVENUE_SUM" AS "REVENUE_SUM"
    FROM "menura_8_semijoin" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_scan" AS (
    SELECT
      "credit_limit" AS "C.CREDIT_LIMIT",
      "id" AS "C.ID",
      "region" AS "C.REGION",
      ROW_NUMBER() OVER () AS "C.menura.row_identity"
    FROM "shop"."customers"
  ),
  "menura_15_filter" AS (
    SELECT
      "C.CREDIT_LIMIT",
      "C.ID",
      "C.REGION",
      "C.menura.row_identity"
    FROM "menura_14_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_16_join" AS (
    SELECT
      "CUSTOMER_ID",
      "ORDER_ID",
      "REVENUE_SUM",
      "C.CREDIT_LIMIT",
      "C.ID",
      "C.REGION",
      "C.menura.row_identity"
    FROM "menura_13_semijoin"
    LEFT JOIN "menura_15_filter" ON "CUSTOMER_ID" = "C.ID"
  ),
  "menura_17_aggregate" AS (
    SELECT
      "C.REGION" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("REVENUE_SUM")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_16_join"
    GROUP BY 1
  ),
  "menura_18_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "order_id" AS "ORDER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_19_filter" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "menura.row_identity"
    FROM "menura_18_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_20_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_21_scan" AS (
    SELECT
      "id" AS "ID"
    FROM "shop"."customers"
  ),
  "menura_22_filter" AS (
    SELECT
      "ID"
    FROM "menura_21_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_23_related" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_20_scan"
    GROUP BY 1
  ),
  "menura_24_visible" AS (
    SELECT
      "ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_22_filter"
    GROUP BY 1
  ),
  "menura_25_semijoin" AS (
    SELECT
      "menura_row"."AMOUNT" AS "AMOUNT",
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_19_filter" AS "menura_row"
    JOIN "menura_23_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_24_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_26_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_27_scan" AS (
    SELECT
      "order_id" AS "ORDER_ID"
    FROM "shop"."shipments"
  ),
  "menura_28_related" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_26_scan"
    GROUP BY 1
  ),
  "menura_29_visible" AS (
    SELECT
      "ORDER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_27_scan"
    GROUP BY 1
  ),
  "menura_30_semijoin" AS (
    SELECT
      "menura_row"."AMOUNT" AS "AMOUNT",
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."ORDER_ID" AS "ORDER_ID",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_25_semijoin" AS "menura_row"
    JOIN "menura_28_related" AS "menura_related" ON "menura_row"."ORDER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_29_visible" AS "menura_visible" ON "menura_row"."ORDER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_31_join" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "menura.row_identity",
      "C.CREDIT_LIMIT",
      "C.ID",
      "C.REGION",
      "C.menura.row_identity"
    FROM "menura_30_semijoin"
    LEFT JOIN "menura_15_filter" ON "CUSTOMER_ID" = "C.ID"
  ),
  "menura_32_deduplicate" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "ORDER_ID",
      "menura.row_identity",
      "C.CREDIT_LIMIT",
      "C.ID",
      "C.REGION",
      "C.menura.row_identity"
    FROM "menura_31_join"
    WHERE "C.menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "C.REGION", "C.menura.row_identity") = 1
  ),
  "menura_33_aggregate" AS (
    SELECT
      "C.REGION" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("C.CREDIT_LIMIT")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_32_deduplicate"
    GROUP BY 1
  ),
  "menura_34_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_17_aggregate"
  ),
  "menura_35_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_33_aggregate"
  ),
  "menura_36_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_17_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_33_aggregate"
  ),
  "menura_37_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_36_keys" AS "menura_keys"
    LEFT JOIN "menura_34_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_35_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_38_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "revenue",
      "metric_2_component_1" AS "credit"
    FROM "menura_37_stitch"
  ),
  "menura_39_sort" AS (
    SELECT
      "region",
      "revenue",
      "credit"
    FROM "menura_38_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "revenue",
  "credit"
FROM "menura_39_sort"
ORDER BY "region" ASC NULLS LAST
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