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
      "account_id" AS "H.ACCOUNT_ID"
    FROM "shop"."holders"
  ),
  "menura_3_join" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "H.ACCOUNT_ID"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON "H.ACCOUNT_ID" = "ACCOUNT_ID"
  ),
  "menura_4_scan" AS (
    SELECT
      "account_id" AS "A.ACCOUNT_ID",
      "region" AS "A.REGION"
    FROM "shop"."accounts"
  ),
  "menura_5_join" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "H.ACCOUNT_ID",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_3_join"
    INNER JOIN "menura_4_scan" ON "ACCOUNT_ID" = "A.ACCOUNT_ID"
  ),
  "menura_6_deduplicate" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "H.ACCOUNT_ID",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_5_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "A.REGION", "menura.row_identity") = 1
  ),
  "menura_7_aggregate" AS (
    SELECT
      "A.REGION" AS "dimension_1",
      CAST(SUM("BALANCE") AS HUGEINT) AS "metric_2_component_1"
    FROM "menura_6_deduplicate"
    GROUP BY 1
  ),
  "menura_8_deduplicate" AS (
    SELECT
      "ACCOUNT_ID",
      "BALANCE",
      "PERIOD",
      "menura.row_identity",
      "H.ACCOUNT_ID",
      "A.ACCOUNT_ID",
      "A.REGION"
    FROM "menura_5_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "A.REGION", "menura.row_identity") = 1
  ),
  "menura_9_scan" AS (
    SELECT
      "account_id" AS "ACCOUNT_ID",
      "closed" AS "CLOSED",
      "opened" AS "OPENED"
    FROM "shop"."accounts"
  ),
  "menura_10_aggregate" AS (
    SELECT
      CAST(date_trunc('month', "PERIOD") AS DATE) AS "period"
    FROM "menura_6_deduplicate"
    GROUP BY 1
  ),
  "menura_11_population" AS (
    SELECT
      "menura_row"."ACCOUNT_ID" AS "ACCOUNT_ID",
      "menura_period"."period" AS "period"
    FROM "menura_9_scan" AS "menura_row"
    JOIN "menura_10_aggregate" AS "menura_period" ON "menura_row"."OPENED" <= CAST("menura_period"."period" + INTERVAL 1 MONTH - INTERVAL 1 DAY AS DATE) AND ("menura_row"."CLOSED" IS NULL OR "menura_row"."CLOSED" >= "menura_period"."period")
    WHERE "menura_row"."ACCOUNT_ID" IS NOT NULL
    GROUP BY 1, 2
  ),
  "menura_12_values" AS (
    SELECT
      "A.REGION" AS "dimension_1",
      "ACCOUNT_ID" AS "entity_1",
      CAST(date_trunc('month', "PERIOD") AS DATE) AS "menura.period",
      SUM("BALANCE") AS "metric_1_component_1"
    FROM "menura_8_deduplicate"
    GROUP BY 1, 2, 3
  ),
  "menura_13_checked" AS (
    SELECT
      "menura_value"."dimension_1",
      "menura_value"."entity_1",
      "menura_value"."menura.period",
      "menura_value"."metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_12_values" AS "menura_value"
    LEFT JOIN "menura_11_population" AS "menura_expected" ON "menura_value"."entity_1" = "menura_expected"."ACCOUNT_ID" AND "menura_value"."menura.period" = "menura_expected"."period"
    WHERE "menura_expected"."period" IS NOT NULL
  ),
  "menura_14_selected" AS (
    SELECT
      "dimension_1",
      MAX("menura.period") AS "menura.period"
    FROM "menura_12_values"
    GROUP BY 1
  ),
  "menura_15_snapshot" AS (
    SELECT
      "menura_candidate"."dimension_1",
      "menura_candidate"."entity_1",
      CAST("menura_candidate"."metric_1_component_1" AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_13_checked" AS "menura_candidate"
    JOIN "menura_14_selected" AS "menura_selected" ON "menura_candidate"."dimension_1" IS NOT DISTINCT FROM "menura_selected"."dimension_1" AND "menura_candidate"."menura.period" = "menura_selected"."menura.period"
  ),
  "menura_16_aggregate" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      CAST(SUM("metric_1_component_1") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_15_snapshot"
    GROUP BY 1
  ),
  "menura_17_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_7_aggregate"
  ),
  "menura_18_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_16_aggregate"
  ),
  "menura_19_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_7_aggregate"
    UNION
    SELECT
      "dimension_1"
    FROM "menura_16_aggregate"
  ),
  "menura_20_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_1_component_1" ELSE NULL END AS "metric_1_component_1"
    FROM "menura_19_keys" AS "menura_keys"
    LEFT JOIN "menura_17_present" AS "menura_branch_1" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_1"."dimension_1"
    LEFT JOIN "menura_18_present" AS "menura_branch_2" ON "menura_keys"."dimension_1" IS NOT DISTINCT FROM "menura_branch_2"."dimension_1"
  ),
  "menura_21_project" AS (
    SELECT
      "dimension_1" AS "region",
      "metric_1_component_1" AS "last",
      "metric_2_component_1" AS "total"
    FROM "menura_20_stitch"
  ),
  "menura_22_sort" AS (
    SELECT
      "region",
      "last",
      "total"
    FROM "menura_21_project"
    ORDER BY "region" ASC NULLS LAST
  )
SELECT
  "region",
  "last",
  "total"
FROM "menura_22_sort"
ORDER BY "region" ASC NULLS LAST