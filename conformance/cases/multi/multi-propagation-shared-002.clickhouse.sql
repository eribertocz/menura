WITH
  "menura_1_scan" AS (
    SELECT
      "c1_id" AS "C1_ID",
      "h1_id" AS "H1_ID"
    FROM "shop"."h1"
  ),
  "menura_2_scan" AS (
    SELECT
      "c1_id" AS "C1_ID"
    FROM "shop"."c1"
  ),
  "menura_3_scan" AS (
    SELECT
      "c1_id" AS "C1_ID",
      "c2_id" AS "C2_ID",
      "region" AS "REGION"
    FROM "shop"."c1"
  ),
  "menura_4_filter" AS (
    SELECT
      "C1_ID",
      "C2_ID",
      "REGION"
    FROM "menura_3_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_5_scan" AS (
    SELECT
      "c2_id" AS "C2_ID"
    FROM "shop"."c2"
  ),
  "menura_6_scan" AS (
    SELECT
      "c2_id" AS "C2_ID",
      "c3_id" AS "C3_ID",
      "region" AS "REGION"
    FROM "shop"."c2"
  ),
  "menura_7_filter" AS (
    SELECT
      "C2_ID",
      "C3_ID",
      "REGION"
    FROM "menura_6_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_8_scan" AS (
    SELECT
      "c3_id" AS "C3_ID"
    FROM "shop"."c3"
  ),
  "menura_9_scan" AS (
    SELECT
      "c3_id" AS "C3_ID",
      "region" AS "REGION"
    FROM "shop"."c3"
  ),
  "menura_10_filter" AS (
    SELECT
      "C3_ID",
      "REGION"
    FROM "menura_9_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "REGION" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("REGION")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_11_related" AS (
    SELECT
      "C3_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_8_scan"
    GROUP BY 1
  ),
  "menura_12_visible" AS (
    SELECT
      "C3_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_filter"
    GROUP BY 1
  ),
  "menura_13_semijoin" AS (
    SELECT
      "menura_row"."C2_ID" AS "C2_ID",
      "menura_row"."C3_ID" AS "C3_ID",
      "menura_row"."REGION" AS "REGION"
    FROM "menura_7_filter" AS "menura_row"
    JOIN "menura_11_related" AS "menura_related" ON "menura_row"."C3_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_12_visible" AS "menura_visible" ON "menura_row"."C3_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_14_related" AS (
    SELECT
      "C2_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_scan"
    GROUP BY 1
  ),
  "menura_15_visible" AS (
    SELECT
      "C2_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_13_semijoin"
    GROUP BY 1
  ),
  "menura_16_semijoin" AS (
    SELECT
      "menura_row"."C1_ID" AS "C1_ID",
      "menura_row"."C2_ID" AS "C2_ID",
      "menura_row"."REGION" AS "REGION"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_14_related" AS "menura_related" ON "menura_row"."C2_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_15_visible" AS "menura_visible" ON "menura_row"."C2_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_17_related" AS (
    SELECT
      "C1_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_2_scan"
    GROUP BY 1
  ),
  "menura_18_visible" AS (
    SELECT
      "C1_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_semijoin"
    GROUP BY 1
  ),
  "menura_19_semijoin" AS (
    SELECT
      "menura_row"."C1_ID" AS "C1_ID",
      "menura_row"."H1_ID" AS "H1_ID"
    FROM "menura_1_scan" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."C1_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."C1_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_aggregate" AS (
    SELECT
      accurateCast(coalesce(count("H1_ID"), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_19_semijoin"
  ),
  "menura_21_scan" AS (
    SELECT
      "c1_id" AS "C1_ID",
      "h2_id" AS "H2_ID"
    FROM "shop"."h2"
  ),
  "menura_22_scan" AS (
    SELECT
      "c1_id" AS "C1_ID"
    FROM "shop"."c1"
  ),
  "menura_23_related" AS (
    SELECT
      "C1_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_22_scan"
    GROUP BY 1
  ),
  "menura_24_visible" AS (
    SELECT
      "C1_ID" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_semijoin"
    GROUP BY 1
  ),
  "menura_25_semijoin" AS (
    SELECT
      "menura_row"."C1_ID" AS "C1_ID",
      "menura_row"."H2_ID" AS "H2_ID"
    FROM "menura_21_scan" AS "menura_row"
    JOIN "menura_23_related" AS "menura_related" ON "menura_row"."C1_ID" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_24_visible" AS "menura_visible" ON "menura_row"."C1_ID" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_26_aggregate" AS (
    SELECT
      accurateCast(coalesce(count("H2_ID"), 0), 'Nullable(Int64)') AS "metric_2_component_1"
    FROM "menura_25_semijoin"
  ),
  "menura_27_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_20_aggregate"
  ),
  "menura_28_present" AS (
    SELECT
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_26_aggregate"
  ),
  "menura_29_stitch" AS (
    SELECT
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_2_component_1"
    FROM "menura_27_present" AS "menura_branch_1"
    LEFT JOIN "menura_28_present" AS "menura_branch_2" ON TRUE
  ),
  "menura_30_project" AS (
    SELECT
      "metric_1_component_1" AS "h1_count",
      "metric_2_component_1" AS "h2_count"
    FROM "menura_29_stitch"
  )
SELECT
  "h1_count",
  "h2_count"
FROM "menura_30_project"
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