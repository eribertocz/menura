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
      CAST(sumOrNull("AMOUNT") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1",
      accurateCast(sumOrNull(toInt256("UNITS")), 'Nullable(Int128)') AS "metric_1_component_2"
    FROM "menura_2_filter"
    GROUP BY 1
  ),
  "menura_4_project" AS (
    SELECT
      "dimension_1" AS "region",
      CAST(CASE WHEN toFloat64("metric_1_component_2") = 0 THEN NULL ELSE toFloat64("metric_1_component_1") / toFloat64("metric_1_component_2") END AS Nullable(Float64)) AS "revenue_per_unit"
    FROM "menura_3_aggregate"
  ),
  "menura_5_rank" AS (
    SELECT
      "region",
      "revenue_per_unit",
      accurateCast(rank() OVER (ORDER BY "revenue_per_unit" IS NULL DESC NULLS LAST, isNaN("revenue_per_unit") ASC NULLS LAST, if(isNaN("revenue_per_unit"), 0, "revenue_per_unit") ASC NULLS FIRST), 'Int64') AS "asc_first",
      accurateCast(rank() OVER (ORDER BY "revenue_per_unit" IS NULL ASC NULLS LAST, isNaN("revenue_per_unit") ASC NULLS LAST, if(isNaN("revenue_per_unit"), 0, "revenue_per_unit") ASC NULLS LAST), 'Int64') AS "asc_last",
      accurateCast(rank() OVER (ORDER BY "revenue_per_unit" IS NULL DESC NULLS LAST, isNaN("revenue_per_unit") DESC NULLS LAST, if(isNaN("revenue_per_unit"), 0, "revenue_per_unit") DESC NULLS FIRST), 'Int64') AS "desc_first",
      accurateCast(rank() OVER (ORDER BY "revenue_per_unit" IS NULL ASC NULLS LAST, isNaN("revenue_per_unit") DESC NULLS LAST, if(isNaN("revenue_per_unit"), 0, "revenue_per_unit") DESC NULLS LAST), 'Int64') AS "desc_last"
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