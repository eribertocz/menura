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
      "customer_id" AS "J1.CUSTOMER_ID",
      "region" AS "J1.REGION"
    FROM "shop"."customers"
  ),
  "menura_3_join" AS (
    SELECT
      "AMOUNT",
      "menura.row_identity",
      "J1.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."J1.CUSTOMER_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "AMOUNT",
      "J1.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J1.REGION", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "J1.REGION" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "sales"
    FROM "menura_5_aggregate"
  ),
  "menura_7_project" AS (
    SELECT
      "region" AS "customers.region",
      "sales" AS "sales",
      accurateCast({p1:Int64}, 'Nullable(Int64)') AS "level"
    FROM "menura_6_project"
  ),
  "menura_8_scan" AS (
    SELECT
      "amount" AS "AMOUNT"
    FROM "shop"."orders"
  ),
  "menura_9_aggregate" AS (
    SELECT
      accurateCast(sumOrNull(toInt256("AMOUNT")), 'Nullable(Int128)') AS "metric_1_component_1"
    FROM "menura_8_scan"
  ),
  "menura_10_project" AS (
    SELECT
      "metric_1_component_1" AS "sales"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      CAST(NULL AS Nullable(String)) AS "customers.region",
      "sales" AS "sales",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "level"
    FROM "menura_10_project"
  ),
  "menura_12_concatenate" AS (
    SELECT
      "customers.region",
      "sales",
      "level"
    FROM "menura_7_project"
    UNION ALL
    SELECT
      "customers.region",
      "sales",
      "level"
    FROM "menura_11_project"
  ),
  "menura_13_sort" AS (
    SELECT
      "customers.region",
      "sales",
      "level"
    FROM "menura_12_concatenate"
    ORDER BY "level" ASC NULLS LAST, "customers.region" ASC NULLS LAST
  )
SELECT
  "customers.region",
  "sales",
  "level"
FROM "menura_13_sort"
ORDER BY "level" ASC NULLS LAST, "customers.region" ASC NULLS LAST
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