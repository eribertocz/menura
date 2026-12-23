WITH
  "menura_1_scan" AS (
    SELECT
      "l1a_id" AS "L1A_ID",
      "l1b_id" AS "L1B_ID",
      "sale_id" AS "SALE_ID"
    FROM "shop"."sales"
  ),
  "menura_2_scan" AS (
    SELECT
      "l1a_id" AS "L1A_ID"
    FROM "shop"."l1a"
  ),
  "menura_3_scan" AS (
    SELECT
      "l1a_id" AS "L1A_ID",
      "l2a_id" AS "L2A_ID",
      "l2b_id" AS "L2B_ID"
    FROM "shop"."l1a"
  ),
  "menura_4_scan" AS (
    SELECT
      "l2a_id" AS "L2A_ID"
    FROM "shop"."l2a"
  ),
  "menura_5_scan" AS (
    SELECT
      "l2a_id" AS "L2A_ID",
      "last_id" AS "LAST_ID"
    FROM "shop"."l2a"
  ),
  "menura_6_scan" AS (
    SELECT
      "last_id" AS "LAST_ID"
    FROM "shop"."last"
  ),
  "menura_7_scan" AS (
    SELECT
      "last_id" AS "LAST_ID",
      "region" AS "REGION"
    FROM "shop"."last"
  ),
  "menura_8_filter" AS (
    SELECT
      "LAST_ID",
      "REGION"
    FROM "menura_7_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_9_related" AS (
    SELECT
      "LAST_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_6_scan"
    GROUP BY 1
  ),
  "menura_10_visible" AS (
    SELECT
      "LAST_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_8_filter"
    GROUP BY 1
  ),
  "menura_11_semijoin" AS (
    SELECT
      "menura_row"."L2A_ID" AS "L2A_ID",
      "menura_row"."LAST_ID" AS "LAST_ID"
    FROM "menura_5_scan" AS "menura_row"
    JOIN "menura_9_related" AS "menura_related" ON "menura_row"."LAST_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_10_visible" AS "menura_visible" ON "menura_row"."LAST_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_12_related" AS (
    SELECT
      "L2A_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_4_scan"
    GROUP BY 1
  ),
  "menura_13_visible" AS (
    SELECT
      "L2A_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_11_semijoin"
    GROUP BY 1
  ),
  "menura_14_semijoin" AS (
    SELECT
      "menura_row"."L1A_ID" AS "L1A_ID",
      "menura_row"."L2A_ID" AS "L2A_ID",
      "menura_row"."L2B_ID" AS "L2B_ID"
    FROM "menura_3_scan" AS "menura_row"
    JOIN "menura_12_related" AS "menura_related" ON "menura_row"."L2A_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_13_visible" AS "menura_visible" ON "menura_row"."L2A_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_15_scan" AS (
    SELECT
      "l2b_id" AS "L2B_ID"
    FROM "shop"."l2b"
  ),
  "menura_16_scan" AS (
    SELECT
      "l2b_id" AS "L2B_ID",
      "last_id" AS "LAST_ID"
    FROM "shop"."l2b"
  ),
  "menura_17_scan" AS (
    SELECT
      "last_id" AS "LAST_ID"
    FROM "shop"."last"
  ),
  "menura_18_related" AS (
    SELECT
      "LAST_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_17_scan"
    GROUP BY 1
  ),
  "menura_19_visible" AS (
    SELECT
      "LAST_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_8_filter"
    GROUP BY 1
  ),
  "menura_20_semijoin" AS (
    SELECT
      "menura_row"."L2B_ID" AS "L2B_ID",
      "menura_row"."LAST_ID" AS "LAST_ID"
    FROM "menura_16_scan" AS "menura_row"
    JOIN "menura_18_related" AS "menura_related" ON "menura_row"."LAST_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_19_visible" AS "menura_visible" ON "menura_row"."LAST_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_21_related" AS (
    SELECT
      "L2B_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_15_scan"
    GROUP BY 1
  ),
  "menura_22_visible" AS (
    SELECT
      "L2B_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_20_semijoin"
    GROUP BY 1
  ),
  "menura_23_semijoin" AS (
    SELECT
      "menura_row"."L1A_ID" AS "L1A_ID",
      "menura_row"."L2A_ID" AS "L2A_ID",
      "menura_row"."L2B_ID" AS "L2B_ID"
    FROM "menura_14_semijoin" AS "menura_row"
    JOIN "menura_21_related" AS "menura_related" ON "menura_row"."L2B_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_22_visible" AS "menura_visible" ON "menura_row"."L2B_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_24_related" AS (
    SELECT
      "L1A_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_2_scan"
    GROUP BY 1
  ),
  "menura_25_visible" AS (
    SELECT
      "L1A_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_23_semijoin"
    GROUP BY 1
  ),
  "menura_26_semijoin" AS (
    SELECT
      "menura_row"."L1A_ID" AS "L1A_ID",
      "menura_row"."L1B_ID" AS "L1B_ID",
      "menura_row"."SALE_ID" AS "SALE_ID"
    FROM "menura_1_scan" AS "menura_row"
    JOIN "menura_24_related" AS "menura_related" ON "menura_row"."L1A_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_25_visible" AS "menura_visible" ON "menura_row"."L1A_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_27_scan" AS (
    SELECT
      "l1b_id" AS "L1B_ID"
    FROM "shop"."l1b"
  ),
  "menura_28_scan" AS (
    SELECT
      "l1b_id" AS "L1B_ID",
      "l2a_id" AS "L2A_ID",
      "l2b_id" AS "L2B_ID"
    FROM "shop"."l1b"
  ),
  "menura_29_scan" AS (
    SELECT
      "l2a_id" AS "L2A_ID"
    FROM "shop"."l2a"
  ),
  "menura_30_related" AS (
    SELECT
      "L2A_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_29_scan"
    GROUP BY 1
  ),
  "menura_31_visible" AS (
    SELECT
      "L2A_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_11_semijoin"
    GROUP BY 1
  ),
  "menura_32_semijoin" AS (
    SELECT
      "menura_row"."L1B_ID" AS "L1B_ID",
      "menura_row"."L2A_ID" AS "L2A_ID",
      "menura_row"."L2B_ID" AS "L2B_ID"
    FROM "menura_28_scan" AS "menura_row"
    JOIN "menura_30_related" AS "menura_related" ON "menura_row"."L2A_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_31_visible" AS "menura_visible" ON "menura_row"."L2A_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_33_scan" AS (
    SELECT
      "l2b_id" AS "L2B_ID"
    FROM "shop"."l2b"
  ),
  "menura_34_related" AS (
    SELECT
      "L2B_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_33_scan"
    GROUP BY 1
  ),
  "menura_35_visible" AS (
    SELECT
      "L2B_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_20_semijoin"
    GROUP BY 1
  ),
  "menura_36_semijoin" AS (
    SELECT
      "menura_row"."L1B_ID" AS "L1B_ID",
      "menura_row"."L2A_ID" AS "L2A_ID",
      "menura_row"."L2B_ID" AS "L2B_ID"
    FROM "menura_32_semijoin" AS "menura_row"
    JOIN "menura_34_related" AS "menura_related" ON "menura_row"."L2B_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_35_visible" AS "menura_visible" ON "menura_row"."L2B_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_37_related" AS (
    SELECT
      "L1B_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_27_scan"
    GROUP BY 1
  ),
  "menura_38_visible" AS (
    SELECT
      "L1B_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_36_semijoin"
    GROUP BY 1
  ),
  "menura_39_semijoin" AS (
    SELECT
      "menura_row"."L1A_ID" AS "L1A_ID",
      "menura_row"."L1B_ID" AS "L1B_ID",
      "menura_row"."SALE_ID" AS "SALE_ID"
    FROM "menura_26_semijoin" AS "menura_row"
    JOIN "menura_37_related" AS "menura_related" ON "menura_row"."L1B_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_38_visible" AS "menura_visible" ON "menura_row"."L1B_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_40_aggregate" AS (
    SELECT
      accurateCast(coalesce(count("SALE_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_39_semijoin"
  ),
  "menura_41_project" AS (
    SELECT
      "metric_1_component_1" AS "sale_count"
    FROM "menura_40_aggregate"
  )
SELECT
  "sale_count"
FROM "menura_41_project"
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