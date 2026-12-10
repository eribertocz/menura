WITH
  "menura_1_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "sale_id" AS "SALE_ID",
      "sold_on" AS "SOLD_ON",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."sales"
  ),
  "menura_2_scan" AS (
    SELECT
      "customer_id" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "segment" AS "SALE_CUSTOMER.SEGMENT",
      "valid_from" AS "SALE_CUSTOMER.VALID_FROM",
      "valid_to" AS "SALE_CUSTOMER.VALID_TO"
    FROM "shop"."customer_versions"
  ),
  "menura_3_join" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO"
    FROM "menura_1_scan"
    LEFT JOIN "menura_2_scan" ON ("menura_1_scan"."CUSTOMER_ID" = "menura_2_scan"."SALE_CUSTOMER.CUSTOMER_ID") AND ("menura_2_scan"."SALE_CUSTOMER.VALID_FROM" IS NOT NULL) AND ("menura_2_scan"."SALE_CUSTOMER.VALID_FROM" <= "menura_1_scan"."SOLD_ON") AND (("menura_2_scan"."SALE_CUSTOMER.VALID_TO" IS NULL OR "menura_1_scan"."SOLD_ON" < "menura_2_scan"."SALE_CUSTOMER.VALID_TO"))
  ),
  "menura_4_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO"
    FROM "menura_3_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "SALE_CUSTOMER.SEGMENT", CAST(date_trunc('month', "SOLD_ON") AS DATE), "menura.row_identity") = 1
  ),
  "menura_5_aggregate" AS (
    SELECT
      "SALE_CUSTOMER.SEGMENT" AS "dimension_1",
      CAST(date_trunc('month', "SOLD_ON") AS DATE) AS "dimension_2",
      CAST(COUNT("SALE_ID") AS BIGINT) AS "metric_1_component_1",
      CAST(COUNT("SALE_ID") AS BIGINT) AS "metric_2_component_1"
    FROM "menura_4_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_6_scan" AS (
    SELECT
      "customer_id" AS "CUSTOMER_ID",
      "sale_id" AS "SALE_ID",
      "sold_on" AS "SOLD_ON",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."sales"
  ),
  "menura_7_scan" AS (
    SELECT
      "customer_id" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "segment" AS "SALE_CUSTOMER.SEGMENT",
      "valid_from" AS "SALE_CUSTOMER.VALID_FROM",
      "valid_to" AS "SALE_CUSTOMER.VALID_TO"
    FROM "shop"."customer_versions"
  ),
  "menura_8_join" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO"
    FROM "menura_6_scan"
    LEFT JOIN "menura_7_scan" ON ("menura_6_scan"."CUSTOMER_ID" = "menura_7_scan"."SALE_CUSTOMER.CUSTOMER_ID") AND ("menura_7_scan"."SALE_CUSTOMER.VALID_FROM" IS NOT NULL) AND ("menura_7_scan"."SALE_CUSTOMER.VALID_FROM" <= "menura_6_scan"."SOLD_ON") AND (("menura_7_scan"."SALE_CUSTOMER.VALID_TO" IS NULL OR "menura_6_scan"."SOLD_ON" < "menura_7_scan"."SALE_CUSTOMER.VALID_TO"))
  ),
  "menura_9_window" AS (
    SELECT
      "menura_rows"."CUSTOMER_ID" AS "CUSTOMER_ID",
      "menura_rows"."SALE_ID" AS "SALE_ID",
      "menura_rows"."SOLD_ON" AS "SOLD_ON",
      "menura_rows"."menura.row_identity" AS "menura.row_identity",
      "menura_rows"."SALE_CUSTOMER.CUSTOMER_ID" AS "SALE_CUSTOMER.CUSTOMER_ID",
      "menura_rows"."SALE_CUSTOMER.SEGMENT" AS "SALE_CUSTOMER.SEGMENT",
      "menura_rows"."SALE_CUSTOMER.VALID_FROM" AS "SALE_CUSTOMER.VALID_FROM",
      "menura_rows"."SALE_CUSTOMER.VALID_TO" AS "SALE_CUSTOMER.VALID_TO",
      "menura_keys"."menura.key" AS "menura.period"
    FROM "menura_8_join" AS "menura_rows"
    CROSS JOIN (SELECT DISTINCT "dimension_2" AS "menura.key", CAST(date_trunc('month', "dimension_2") AS DATE) AS "menura.key_start" FROM "menura_5_aggregate" WHERE "dimension_2" IS NOT NULL) AS "menura_keys"
    WHERE "menura_rows"."SOLD_ON" IS NOT NULL AND ((date_part('year', "menura_keys"."menura.key_start") * 12 + date_part('month', "menura_keys"."menura.key_start")) - (date_part('year', CAST(date_trunc('month', "menura_rows"."SOLD_ON") AS DATE)) * 12 + date_part('month', CAST(date_trunc('month', "menura_rows"."SOLD_ON") AS DATE)))) >= 0
  ),
  "menura_10_deduplicate" AS (
    SELECT
      "CUSTOMER_ID",
      "SALE_ID",
      "SOLD_ON",
      "menura.row_identity",
      "SALE_CUSTOMER.CUSTOMER_ID",
      "SALE_CUSTOMER.SEGMENT",
      "SALE_CUSTOMER.VALID_FROM",
      "SALE_CUSTOMER.VALID_TO",
      "menura.period"
    FROM "menura_9_window"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "SALE_CUSTOMER.SEGMENT", CAST(date_trunc('month', "menura.period") AS DATE), "menura.row_identity") = 1
  ),
  "menura_11_aggregate" AS (
    SELECT
      "SALE_CUSTOMER.SEGMENT" AS "dimension_1",
      CAST(date_trunc('month', "menura.period") AS DATE) AS "dimension_2",
      CAST(COUNT("SALE_ID") AS BIGINT) AS "metric_1_component_1"
    FROM "menura_10_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_12_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_11_aggregate"
  ),
  "menura_13_lookup" AS (
    SELECT
      "menura_result"."dimension_1" AS "dimension_1",
      "menura_result"."dimension_2" AS "dimension_2",
      "menura_result"."metric_1_component_1" AS "metric_1_component_1",
      "menura_result"."metric_2_component_1" AS "metric_2_component_1",
      CASE WHEN "menura_context"."menura.present" THEN "menura_context"."metric_1_component_1" ELSE CAST(0 AS BIGINT) END AS "context_1_component_1"
    FROM "menura_5_aggregate" AS "menura_result"
    LEFT JOIN "menura_12_present" AS "menura_context" ON "menura_result"."dimension_1" IS NOT DISTINCT FROM "menura_context"."dimension_1" AND "menura_result"."dimension_2" IS NOT DISTINCT FROM "menura_context"."dimension_2"
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "segment",
      "dimension_2" AS "sold_on",
      "metric_1_component_1" AS "sale_count",
      "context_1_component_1" AS "sale_count_running"
    FROM "menura_13_lookup"
  )
SELECT
  "segment",
  "sold_on",
  "sale_count",
  "sale_count_running"
FROM "menura_14_project"