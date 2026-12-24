WITH
  "menura_1_scan" AS (
    SELECT
      "account_id" AS "ACCOUNT_ID",
      "balance" AS "BALANCE",
      "period" AS "PERIOD",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."balances"
  ),
  "menura_2_scan" AS (
    SELECT
      "account_id" AS "A.ACCOUNT_ID",
      "region" AS "A.REGION"
    FROM "shop"."accounts"
  ),
  "menura_3_join" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON "ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "A.REGION", "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "A.REGION" AS "dimension_1",
      CAST(SUM("BALANCE") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_6_deduplicate" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "A.REGION", "menura.row_identity") = 1
  ),
  "menura_7_scan" AS (
    SELECT
      "account_id" AS "ACCOUNT_ID",
      "closed" AS "CLOSED",
      "opened" AS "OPENED"
    FROM "shop"."accounts"
  ),
  "menura_8_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "PERIOD") AS DATE) AS "period"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_9_population" AS (
    SELECT
      "menura_row"."ACCOUNT_ID" AS "ACCOUNT_ID",
      "menura_period"."period" AS "period"
    FROM "menura_7_scan" AS "menura_row"
    JOIN "menura_8_aggregate" AS "menura_period" ON "menura_row"."OPENED" <= CAST("menura_period"."period" + INTERVAL 1 MONTH - INTERVAL 1 DAY AS DATE) AND ("menura_row"."CLOSED" IS NULL OR "menura_row"."CLOSED" >= "menura_period"."period")
    WHERE "menura_row"."ACCOUNT_ID" IS NOT NULL
    GROUP BY 1, 2
  ),
  "menura_10_values" AS (
    SELECT
      "A.REGION" AS "dimension_1",
      "ACCOUNT_ID" AS "entity_1",
      CAST(date_trunc('month', "PERIOD") AS DATE) AS "menura.period",
      SUM("BALANCE") AS "metric_3_component_1"
    FROM "menura_6_deduplicate"
    GROUP BY 1, 2, 3
  ),
  "menura_11_checked" AS (
    SELECT
      "menura_value"."dimension_1",
      "menura_value"."entity_1",
      "menura_value"."menura.period",
      "menura_value"."metric_3_component_1" AS "metric_3_component_1"
    FROM "menura_10_values" AS "menura_value"
    LEFT JOIN "menura_9_population" AS "menura_expected" ON "menura_value"."entity_1" = "menura_expected"."ACCOUNT_ID" AND "menura_value"."menura.period" = "menura_expected"."period"
    WHERE "menura_expected"."period" IS NOT NULL
  ),
  "menura_12_snapshot" AS (
    SELECT
      "dimension_1",
      "entity_1",
      CAST("metric_3_component_1" AS HUGEINT) AS "metric_3_component_1"
    FROM "menura_11_checked"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "dimension_1", "entity_1" ORDER BY "menura.period" ASC NULLS LAST) = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      CAST(SUM("metric_3_component_1") AS HUGEINT) AS "metric_3_component_1"
    FROM "menura_12_snapshot"
    GROUP BY 1
  ),
  "menura_14_deduplicate" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "A.REGION", "menura.row_identity") = 1
  ),
  "menura_15_scan" AS (
    SELECT
      "account_id" AS "ACCOUNT_ID",
      "closed" AS "CLOSED",
      "opened" AS "OPENED"
    FROM "shop"."accounts"
  ),
  "menura_16_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "PERIOD") AS DATE) AS "period"
    FROM "menura_4_deduplicate"
    GROUP BY 1
  ),
  "menura_17_population" AS (
    SELECT
      "menura_row"."ACCOUNT_ID" AS "ACCOUNT_ID",
      "menura_period"."period" AS "period"
    FROM "menura_15_scan" AS "menura_row"
    JOIN "menura_16_aggregate" AS "menura_period" ON "menura_row"."OPENED" <= CAST("menura_period"."period" + INTERVAL 1 MONTH - INTERVAL 1 DAY AS DATE) AND ("menura_row"."CLOSED" IS NULL OR "menura_row"."CLOSED" >= "menura_period"."period")
    WHERE "menura_row"."ACCOUNT_ID" IS NOT NULL
    GROUP BY 1, 2
  ),
  "menura_18_values" AS (
    SELECT
      "A.REGION" AS "dimension_1",
      "ACCOUNT_ID" AS "entity_1",
      CAST(date_trunc('month', "PERIOD") AS DATE) AS "menura.period",
      SUM("BALANCE") AS "metric_2_component_1"
    FROM "menura_14_deduplicate"
    GROUP BY 1, 2, 3
  ),
  "menura_19_checked" AS (
    SELECT
      "menura_value"."dimension_1",
      "menura_value"."entity_1",
      "menura_value"."menura.period",
      "menura_value"."metric_2_component_1" AS "metric_2_component_1"
    FROM "menura_18_values" AS "menura_value"
    LEFT JOIN "menura_17_population" AS "menura_expected" ON "menura_value"."entity_1" = "menura_expected"."ACCOUNT_ID" AND "menura_value"."menura.period" = "menura_expected"."period"
    WHERE "menura_expected"."period" IS NOT NULL
  ),
  "menura_20_selected" AS (
    SELECT
      "dimension_1",
      MAX("menura.period") AS "menura.period"
    FROM "menura_18_values"
    GROUP BY 1
  ),
  "menura_21_snapshot" AS (
    SELECT
      "menura_candidate"."dimension_1",
      "menura_candidate"."entity_1",
      CAST("menura_candidate"."metric_2_component_1" AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_19_checked" AS "menura_candidate"
    JOIN "menura_20_selected" AS "menura_selected" ON "menura_candidate"."dimension_1" IS NOT DISTINCT FROM "menura_selected"."dimension_1" AND "menura_candidate"."menura.period" = "menura_selected"."menura.period"
  ),
  "menura_22_aggregate" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      CAST(SUM("metric_2_component_1") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_21_snapshot"
    GROUP BY 1
  ),
  "menura_23_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_5_aggregate"
  ),
  "menura_24_present" AS (
    SELECT
      "dimension_1",
      "metric_3_component_1",
      TRUE AS "menura.present"
    FROM "menura_13_aggregate"
  ),
  "menura_25_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_22_aggregate"
  ),
  "menura_26_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_5_aggregate"
    UNION
    SELECT
      "dimension_1"
    FROM "menura_13_aggregate"
    UNION
    SELECT
      "dimension_1"
    FROM "menura_22_aggregate"
  ),
  "menura_27_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_3_component_1" ELSE NULL END AS "metric_3_component_1",
      CASE WHEN "menura_branch_3"."menura.present" THEN "menura_branch_3"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_26_keys" AS "menura_keys"
    LEFT JOIN "menura_23_present" AS "menura_branch_1" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_1"."dimension_1"
    LEFT JOIN "menura_24_present" AS "menura_branch_2" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_2"."dimension_1"
    LEFT JOIN "menura_25_present" AS "menura_branch_3" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_3"."dimension_1"
  ),
  "menura_28_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "total",
      "metric_2_component_1" AS "last",
      "metric_3_component_1" AS "first"
    FROM "menura_27_stitch"
  ),
  "menura_29_sort" AS (
    SELECT
      "region",
      "total",
      "last",
      "first"
    FROM "menura_28_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "total",
  "last",
  "first"
FROM "menura_29_sort"
ORDER BY "region" ASC NULLS LAST