WITH
  "menura_1_scan" AS (
    SELECT
      "Sales Region" AS "REGION"
    FROM "main"."orders"
  ),
  "menura_2_project" AS (
    SELECT
      CAST(CAST('123456789012345678901234567890' AS Decimal(30, 0)) AS Nullable(Decimal(30, 0))) AS "HUGE",
      CAST(toInt64(42) AS Nullable(Decimal(2, 0))) AS "SMALL",
      CAST(CAST('12.50' AS Decimal(4, 2)) AS Nullable(Decimal(4, 2))) AS "PRICE",
      CAST(CAST('0.5' AS Decimal(1, 1)) AS Nullable(Decimal(2, 1))) AS "HALF",
      CAST(1.5e3 AS Nullable(Float64)) AS "THOUSANDS",
      CAST(toDate32('2026-02-03') AS Nullable(Date32)) AS "A_DATE",
      CAST(TRUE AS Nullable(Bool)) AS "YES",
      CAST(FALSE AS Nullable(Bool)) AS "NO",
      CAST(NULL AS Nullable(String)) AS "NOTHING",
      CAST('it''s' AS Nullable(String)) AS "QUOTED"
    FROM "menura_1_scan"
  )
SELECT
  "HUGE",
  "SMALL",
  "PRICE",
  "HALF",
  "THOUSANDS",
  "A_DATE",
  "YES",
  "NO",
  "NOTHING",
  "QUOTED"
FROM "menura_2_project"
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