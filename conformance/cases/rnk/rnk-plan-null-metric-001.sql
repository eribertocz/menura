WITH
  "menura_1_scan" AS (
    SELECT
      "amount" AS "AMOUNT",
      "region" AS "REGION",
      "units" AS "UNITS"
    FROM "shop"."sales"
  ),
  "menura_2_filter" AS (
    SELECT
      "AMOUNT",
      "REGION",
      "UNITS"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_aggregate" AS (
    SELECT
      "REGION" AS "dimension_1",
      CAST(SUM("AMOUNT") AS DECIMAL(38,2)) AS "metric_1_component_1",
      CAST(SUM("UNITS") AS HUGEINT) AS "metric_1_component_2"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "region",
      CAST(CASE WHEN CAST("metric_1_component_2" AS DOUBLE) = 0 THEN NULL ELSE CAST("metric_1_component_1" AS DOUBLE) / CAST("metric_1_component_2" AS DOUBLE) END AS DOUBLE) AS "revenue_per_unit"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "region",
      "revenue_per_unit",
      CAST(RANK() OVER (ORDER BY "revenue_per_unit" ASC NULLS FIRST) AS BIGINT) AS "asc_first",
      CAST(RANK() OVER (ORDER BY "revenue_per_unit" ASC NULLS LAST) AS BIGINT) AS "asc_last",
      CAST(RANK() OVER (ORDER BY "revenue_per_unit" DESC NULLS FIRST) AS BIGINT) AS "desc_first",
      CAST(RANK() OVER (ORDER BY "revenue_per_unit" DESC NULLS LAST) AS BIGINT) AS "desc_last"
    FROM "menura_4_project"
  )
SELECT
  "region",
  "revenue_per_unit",
  "asc_first",
  "asc_last",
  "desc_first",
  "desc_last"
FROM "menura_5_rank"