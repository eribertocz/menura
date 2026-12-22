WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "store_id" AS "STORE_ID",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "shop"."orders"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "STORE_ID",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "city" AS "S.CITY",
      "id" AS "S.ID"
    FROM "shop"."stores"
  ),
  "menura_4_join" AS (
    SELECT
      "AMOUNT",
      "STORE_ID",
      "menura.row_identity",
      "S.CITY",
      "S.ID"
    FROM "menura_2_filter"
    LEFT JOIN "menura_3_scan" ON "STORE_ID" = "S.ID"
  ),
  "menura_5_aggregate" AS (
    SELECT
      "S.CITY" AS "dimension_1",
      CAST(SUM("AMOUNT") AS HUGEINT) AS "metric_1_component_1"
    FROM "menura_4_join"
    GROUP BY 1
  ),
  "menura_6_project" AS (
    SELECT
      "dimension_1" AS "city",
      "metric_1_component_1" AS "revenue"
    FROM "menura_5_aggregate"
  ),
  "menura_7_sort" AS (
    SELECT
      "city",
      "revenue"
    FROM "menura_6_project"
    ORDER BY "city" ASC NULLS LAST
  )
SELECT
  "city",
  "revenue"
FROM "menura_7_sort"
ORDER BY "city" ASC NULLS LAST