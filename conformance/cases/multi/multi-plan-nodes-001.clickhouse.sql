WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      "status" AS "STATUS",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "CUSTOMER_ID",
      "STATUS",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND ("STATUS" <> 'void')
  ),
  "menura_3_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID"
    FROM "shop"."customers"
  ),
  "menura_4_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "region" AS "REGION"
    FROM "shop"."customers"
  ),
  "menura_5_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "REGION"
    FROM "menura_4_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_6_related" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row"."AMOUNT" AS "AMOUNT",
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."STATUS" AS "STATUS",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON CAST("menura_row"."CUSTOMER_ID" AS Nullable(Int128)) = CAST("menura_related"."menura.key_1" AS Nullable(Int128))
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON CAST("menura_row"."CUSTOMER_ID" AS Nullable(Int128)) = CAST("menura_visible"."menura.key_1" AS Nullable(Int128))
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "city" AS "J1.CITY",
      "customer_id" AS "J1.CUSTOMER_ID",
      "region" AS "J1.REGION"
    FROM "shop"."customers"
  ),
  "menura_10_filter" AS (
    SELECT
      "J1.CITY",
      "J1.CUSTOMER_ID",
      "J1.REGION"
    FROM "menura_9_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "J1.REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("J1.REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_11_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.CITY"
    FROM "menura_8_semijoin"
    LEFT JOIN "menura_10_filter" ON CAST("menura_8_semijoin"."CUSTOMER_ID" AS Nullable(Int128)) = CAST("menura_10_filter"."J1.CUSTOMER_ID" AS Nullable(Int128))
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.CITY"
    FROM "menura_11_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.CITY", "menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      "J1.CITY" AS "dimension_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_12_deduplicate"
    GROUP BY 1
  ),
  "menura_14_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "customer_id" AS "CUSTOMER_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."refunds"
  ),
  "menura_15_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID"
    FROM "shop"."customers"
  ),
  "menura_16_related" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_15_scan"
    GROUP BY 1
  ),
  "menura_17_visible" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_18_semijoin" AS (
    SELECT
      "menura_row"."AMOUNT" AS "AMOUNT",
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_14_scan" AS "menura_row"
    JOIN "menura_16_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_17_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_19_scan" AS (
    SELECT
      "city" AS "J1.CITY",
      "customer_id" AS "J1.CUSTOMER_ID",
      "region" AS "J1.REGION"
    FROM "shop"."customers"
  ),
  "menura_20_filter" AS (
    SELECT
      "J1.CITY",
      "J1.CUSTOMER_ID",
      "J1.REGION"
    FROM "menura_19_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "J1.REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("J1.REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_21_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.CITY"
    FROM "menura_18_semijoin"
    LEFT JOIN "menura_20_filter" ON "menura_18_semijoin"."CUSTOMER_ID" = "menura_20_filter"."J1.CUSTOMER_ID"
  ),
  "menura_22_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.CITY"
    FROM "menura_21_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.CITY", "menura.row_identity") = 1
  ),
  "menura_23_aggregate" AS (
    SELECT
      "J1.CITY" AS "dimension_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_22_deduplicate"
    GROUP BY 1
  ),
  "menura_24_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_25_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_23_aggregate"
  ),
  "menura_26_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_13_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_23_aggregate"
  ),
  "menura_27_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1"
    FROM "menura_26_keys" AS "menura_keys"
    LEFT JOIN "menura_24_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_25_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_28_project" AS (
    SELECT
      "dimension_1" AS "city",
      "metric_1_component_1" AS "refund_total",
      "metric_2_component_1" AS "order_total"
    FROM "menura_27_stitch"
  ),
  "menura_29_sort" AS (
    SELECT
      "city",
      "refund_total",
      "order_total"
    FROM "menura_28_project"
    ORDER BY "city" ASC NULLS FIRST
  ),
  "menura_30_limit" AS (
    SELECT
      "city",
      "refund_total",
      "order_total"
    FROM "menura_29_sort"
    ORDER BY "city" ASC NULLS FIRST
    LIMIT 2
  )
SELECT
  "city",
  "refund_total",
  "order_total"
FROM "menura_30_limit"
ORDER BY "city" ASC NULLS FIRST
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