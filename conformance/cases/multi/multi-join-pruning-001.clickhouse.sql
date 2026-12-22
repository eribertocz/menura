WITH
  "menura_1_scan" AS (
    SELECT
      "k0_id" AS "K0_ID",
      "k1_id" AS "K1_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."k0"
  ),
  "menura_2_scan" AS (
    SELECT
      "k1_id" AS "J1.K1_ID",
      "k2_id" AS "J1.K2_ID"
    FROM "shop"."k1"
  ),
  "menura_3_join" AS (
    SELECT
      "K0_ID",
      "menura.row_identity",
      "J1.K2_ID"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "menura_1_scan"."K1_ID" = "menura_2_scan"."J1.K1_ID"
  ),
  "menura_4_scan" AS (
    SELECT
      "k2_id" AS "J2.K2_ID",
      "k3_id" AS "J2.K3_ID"
    FROM "shop"."k2"
  ),
  "menura_5_join" AS (
    SELECT
      "K0_ID",
      "menura.row_identity",
      "J2.K3_ID"
    FROM "menura_3_join"
    LEFT JOIN "menura_4_scan" ON "menura_3_join"."J1.K2_ID" = "menura_4_scan"."J2.K2_ID"
  ),
  "menura_6_scan" AS (
    SELECT
      "k3_id" AS "J3.K3_ID",
      "k4_id" AS "J3.K4_ID"
    FROM "shop"."k3"
  ),
  "menura_7_join" AS (
    SELECT
      "K0_ID",
      "menura.row_identity",
      "J3.K4_ID"
    FROM "menura_5_join"
    LEFT JOIN "menura_6_scan" ON "menura_5_join"."J2.K3_ID" = "menura_6_scan"."J3.K3_ID"
  ),
  "menura_8_scan" AS (
    SELECT
      "k4_id" AS "J4.K4_ID",
      "label" AS "J4.LABEL"
    FROM "shop"."k4"
  ),
  "menura_9_join" AS (
    SELECT
      "K0_ID",
      "menura.row_identity",
      "J4.LABEL"
    FROM "menura_7_join"
    LEFT JOIN "menura_8_scan" ON "menura_7_join"."J3.K4_ID" = "menura_8_scan"."J4.K4_ID"
  ),
  "menura_10_deduplicate" AS (
    SELECT
      "K0_ID",
      "J4.LABEL"
    FROM "menura_9_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "J4.LABEL", "menura.row_identity") = 1
  ),
  "menura_11_aggregate" AS (
    SELECT
      "J4.LABEL" AS "dimension_1",
      accurateCast(coalesce(count("K0_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_10_deduplicate"
    GROUP BY 1
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "label",
      "metric_1_component_1" AS "k0_count"
    FROM "menura_11_aggregate"
  )
SELECT
  "label",
  "k0_count"
FROM "menura_12_project"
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