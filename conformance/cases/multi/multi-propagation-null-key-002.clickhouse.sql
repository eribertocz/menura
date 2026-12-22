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
      "customer_id" AS "CUSTOMER_ID"
    FROM "shop"."customers"
  ),
  "menura_3_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "store_id" AS "STORE_ID"
    FROM "shop"."customers"
  ),
  "menura_4_scan" AS (
    SELECT
      "store_id" AS "STORE_ID"
    FROM "shop"."stores"
  ),
  "menura_5_scan" AS (
    SELECT
      "region" AS "REGION",
      "store_id" AS "STORE_ID"
    FROM "shop"."stores"
  ),
  "menura_6_filter" AS (
    SELECT
      "REGION",
      "STORE_ID"
    FROM "menura_5_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_7_related" AS (
    SELECT
      "STORE_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_4_scan"
    GROUP BY 1
  ),
  "menura_8_visible" AS (
    SELECT
      "STORE_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_6_filter"
    GROUP BY 1
  ),
  "menura_9_semijoin" AS (
    SELECT
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."STORE_ID" AS "STORE_ID"
    FROM "menura_3_scan" AS "menura_row"
    JOIN "menura_7_related" AS "menura_related" ON "menura_row"."STORE_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_8_visible" AS "menura_visible" ON "menura_row"."STORE_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_10_related" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_2_scan"
    GROUP BY 1
  ),
  "menura_11_visible" AS (
    SELECT
      "CUSTOMER_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_9_semijoin"
    GROUP BY 1
  ),
  "menura_12_semijoin" AS (
    SELECT
      "menura_row"."AMOUNT" AS "AMOUNT",
      "menura_row"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_1_scan" AS "menura_row"
    JOIN "menura_10_related" AS "menura_related" ON "menura_row"."CUSTOMER_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_11_visible" AS "menura_visible" ON "menura_row"."CUSTOMER_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_13_scan" AS (
    SELECT
      "customer_id" AS "J1.CUSTOMER_ID",
      "name" AS "J1.NAME",
      "store_id" AS "J1.STORE_ID"
    FROM "shop"."customers"
  ),
  "menura_14_scan" AS (
    SELECT
      "store_id" AS "STORE_ID"
    FROM "shop"."stores"
  ),
  "menura_15_related" AS (
    SELECT
      "STORE_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_14_scan"
    GROUP BY 1
  ),
  "menura_16_visible" AS (
    SELECT
      "STORE_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_6_filter"
    GROUP BY 1
  ),
  "menura_17_semijoin" AS (
    SELECT
      "menura_row"."J1.CUSTOMER_ID" AS "J1.CUSTOMER_ID",
      "menura_row"."J1.NAME" AS "J1.NAME",
      "menura_row"."J1.STORE_ID" AS "J1.STORE_ID"
    FROM "menura_13_scan" AS "menura_row"
    JOIN "menura_15_related" AS "menura_related" ON "menura_row"."J1.STORE_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_16_visible" AS "menura_visible" ON "menura_row"."J1.STORE_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_18_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.NAME"
    FROM "menura_12_semijoin"
    LEFT JOIN "menura_17_semijoin" ON "menura_12_semijoin"."CUSTOMER_ID" = "menura_17_semijoin"."J1.CUSTOMER_ID"
  ),
  "menura_19_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.NAME"
    FROM "menura_18_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.NAME", "menura.row_identity") = 1
  ),
  "menura_20_aggregate" AS (
    SELECT
      "J1.NAME" AS "dimension_1",
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_19_deduplicate"
    GROUP BY 1
  ),
  "menura_21_project" AS (
    SELECT
      "dimension_1" AS "name",
      "metric_1_component_1" AS "order_total"
    FROM "menura_20_aggregate"
  )
SELECT
  "name",
  "order_total"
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