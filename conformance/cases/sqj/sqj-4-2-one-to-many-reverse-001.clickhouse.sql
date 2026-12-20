WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "region" AS "REGION",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."customers"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "V.CUSTOMER_ID",
      "visit_id" AS "V.VISIT_ID"
    FROM "shop"."visits"
  ),
  "menura_3_join" AS (
    SELECT
      "CUSTOMER_ID",
      "REGION",
      "menura.row_identity",
      "V.CUSTOMER_ID",
      "V.VISIT_ID"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "CUSTOMER_ID" = "V.CUSTOMER_ID"
  ),
  "menura_4_filter" AS (
    SELECT
      "CUSTOMER_ID",
      "REGION",
      "menura.row_identity",
      "V.CUSTOMER_ID",
      "V.VISIT_ID"
    FROM "menura_3_join"
    WHERE "V.VISIT_ID" > {p1:Int64}
  ),
  "menura_5_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "REGION",
      "menura.row_identity",
      "V.CUSTOMER_ID",
      "V.VISIT_ID"
    FROM "menura_4_filter"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "REGION", "menura.row_identity") = 1
  ),
  "menura_6_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_5_deduplicate"
    GROUP BY 1
  ),
  "menura_7_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "customers"
    FROM "menura_6_aggregate"
  ),
  "menura_8_sort" AS (
    SELECT
      "region",
      "customers"
    FROM "menura_7_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "customers"
FROM "menura_8_sort"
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