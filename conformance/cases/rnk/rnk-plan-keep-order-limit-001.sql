WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "product" AS "PRODUCT",
      "region" AS "REGION"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "PRODUCT",
      "REGION"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      "PRODUCT" AS "dimension_2",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1"
    FROM "menura_2_filter"
    GROUP BY 1, 2
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "region",
      "dimension_2" AS "product",
      "metric_1_component_1" AS "revenue"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "region",
      "product",
      "revenue",
      CAST(RANK() OVER (PARTITION BY "region" ORDER BY "revenue" DESC NULLS LAST, "product" ASC NULLS LAST) AS BIGINT) AS "rank_in_region"
    FROM "menura_4_project"
  ),
  "menura_6_filter" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "rank_in_region"
    FROM "menura_5_rank"
    WHERE "rank_in_region" <= 2
  ),
  "menura_7_sort" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "rank_in_region"
    FROM "menura_6_filter"
    ORDER BY "revenue" DESC NULLS LAST, "region" ASC NULLS LAST, "product" ASC NULLS LAST
  ),
  "menura_8_limit" AS (
    SELECT
      "region",
      "product",
      "revenue",
      "rank_in_region"
    FROM "menura_7_sort"
    ORDER BY "revenue" DESC NULLS LAST, "region" ASC NULLS LAST, "product" ASC NULLS LAST
    LIMIT 3
  )
SELECT
  "region",
  "product",
  "revenue",
  "rank_in_region"
FROM "menura_8_limit"
ORDER BY "revenue" DESC NULLS LAST, "region" ASC NULLS LAST, "product" ASC NULLS LAST