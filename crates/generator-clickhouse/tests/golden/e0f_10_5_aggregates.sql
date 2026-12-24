WITH
  "menura_1_scan" AS (
    SELECT
      "Amount" AS "AMOUNT",
      "ordered_on" AS "ORDERED_ON",
      "quantity" AS "QUANTITY",
      "Sales Region" AS "REGION"
    FROM "main"."orders"
  ),
  "menura_2_aggregate" AS (
    SELECT
      "REGION" AS "REGION",
      accurateCast(coalesce(countIf(ifNull("QUANTITY" > {p1:Int64}, 0)), 0), 'Nullable(Int64)') AS "ROWS_OVER_ONE",
      accurateCast(coalesce(count("QUANTITY"), 0), 'Nullable(Int64)') AS "VALUES_COUNTED",
      accurateCast(coalesce(count(DISTINCT "REGION"), 0), 'Nullable(Int64)') AS "REGIONS",
      accurateCast(CASE WHEN coalesce(count(toInt256("QUANTITY")), 0) = 0 THEN NULL ELSE sum(DISTINCT toInt256("QUANTITY")) END, 'Nullable(Int64)') AS "DISTINCT_TOTAL",
      CAST(CASE WHEN coalesce(count(if(ifNull("REGION" <> {p2:String}, 0), "AMOUNT", NULL)), 0) = 0 THEN NULL ELSE toFloat64(sum(if(ifNull("REGION" <> {p2:String}, 0), "AMOUNT", NULL))) / toFloat64(count(if(ifNull("REGION" <> {p2:String}, 0), "AMOUNT", NULL))) END AS Nullable(Float64)) AS "MEAN",
      CAST(minOrNull("AMOUNT") AS Nullable(Decimal(10, 2))) AS "LOWEST",
      CAST(maxOrNull("ORDERED_ON") AS Nullable(Date32)) AS "LATEST",
      CAST(CASE WHEN coalesce(count(toFloat64("QUANTITY")), 0) < 2 THEN NULL ELSE stddevSamp(toFloat64("QUANTITY")) END AS Nullable(Float64)) AS "SPREAD",
      CAST(CASE WHEN coalesce(count(toFloat64("QUANTITY")), 0) < 1 THEN NULL ELSE stddevPop(toFloat64("QUANTITY")) END AS Nullable(Float64)) AS "SPREAD_POPULATION",
      CAST(CASE WHEN coalesce(count(toFloat64("QUANTITY")), 0) < 2 THEN NULL ELSE stddevSamp(toFloat64("QUANTITY")) END AS Nullable(Float64)) AS "SPREAD_SAMPLE",
      CAST(CASE WHEN coalesce(count(toFloat64("QUANTITY")), 0) < 2 THEN NULL ELSE varSamp(toFloat64("QUANTITY")) END AS Nullable(Float64)) AS "VARIANCE_OF",
      CAST(CASE WHEN coalesce(count(toFloat64("QUANTITY")), 0) < 1 THEN NULL ELSE varPop(toFloat64("QUANTITY")) END AS Nullable(Float64)) AS "VARIANCE_POPULATION",
      CAST(CASE WHEN coalesce(count(toFloat64("QUANTITY")), 0) < 2 THEN NULL ELSE varSamp(toFloat64("QUANTITY")) END AS Nullable(Float64)) AS "VARIANCE_SAMPLE",
      CAST(CASE WHEN coalesce(count(toFloat64("AMOUNT")), 0) < 1 THEN NULL ELSE quantileExactInclusive(0.5)(toFloat64("AMOUNT")) END AS Nullable(Float64)) AS "MIDDLE",
      CAST(CASE WHEN coalesce(count(toFloat64("AMOUNT")), 0) < 1 THEN NULL ELSE quantileExactInclusive(0.75)(toFloat64("AMOUNT")) END AS Nullable(Float64)) AS "QUARTILE",
      CAST(CASE WHEN coalesce(count(toFloat64("QUANTITY")), 0) < 1 THEN NULL ELSE arraySort(groupArray(toFloat64("QUANTITY")))[greatest(intDiv(count(toFloat64("QUANTITY")) * 1 + 0, 1), 1)] END AS Nullable(Float64)) AS "TOP"
    FROM "menura_1_scan"
    GROUP BY 1
  )
SELECT
  "REGION",
  "ROWS_OVER_ONE",
  "VALUES_COUNTED",
  "REGIONS",
  "DISTINCT_TOTAL",
  "MEAN",
  "LOWEST",
  "LATEST",
  "SPREAD",
  "SPREAD_POPULATION",
  "SPREAD_SAMPLE",
  "VARIANCE_OF",
  "VARIANCE_POPULATION",
  "VARIANCE_SAMPLE",
  "MIDDLE",
  "QUARTILE",
  "TOP"
FROM "menura_2_aggregate"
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