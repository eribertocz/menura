WITH
  "menura_1_scan" AS (
    SELECT
      "Amount" AS "AMOUNT",
      "created_at" AS "CREATED_AT",
      "ordered_on" AS "ORDERED_ON",
      "quantity" AS "QUANTITY",
      "Sales Region" AS "REGION"
    FROM "main"."orders"
  ),
  "menura_2_project" AS (
    SELECT
      CAST(CAST(CASE WHEN "QUANTITY" > {p1:Int64} THEN CAST("REGION" AS Nullable(String)) ELSE CAST({p2:String} AS Nullable(String)) END AS Nullable(String)) AS Nullable(String)) AS "CHOSEN",
      accurateCast(accurateCast(CASE WHEN "AMOUNT" IS NULL THEN accurateCast({p3:Int64}, 'Nullable(Int64)') ELSE accurateCast("QUANTITY", 'Nullable(Int64)') END, 'Nullable(Int64)'), 'Nullable(Int64)') AS "CHOSEN_TOO",
      accurateCast(accurateCast(nullIf("QUANTITY", {p4:Int64}), 'Nullable(Int64)'), 'Nullable(Int64)') AS "UNLESS",
      CAST(CAST(coalesce(CAST("REGION" AS Nullable(String)), CAST({p5:String} AS Nullable(String)), CAST({p6:String} AS Nullable(String))) AS Nullable(String)) AS Nullable(String)) AS "FIRST",
      accurateCast(accurateCast(coalesce(accurateCast("QUANTITY", 'Nullable(Int64)'), accurateCast({p7:Int64}, 'Nullable(Int64)')), 'Nullable(Int64)'), 'Nullable(Int64)') AS "DEFAULTED",
      CAST(CAST(coalesce(CAST("REGION" AS Nullable(String)), CAST({p8:String} AS Nullable(String))) AS Nullable(String)) AS Nullable(String)) AS "DEFAULTED_TOO",
      accurateCast(accurateCast(CASE WHEN "REGION" IS NOT NULL THEN accurateCast({p9:Int64}, 'Nullable(Int64)') ELSE accurateCast({p10:Int64}, 'Nullable(Int64)') END, 'Nullable(Int64)'), 'Nullable(Int64)') AS "EITHER",
      CAST(CAST(coalesce("AMOUNT", 0) AS Nullable(Decimal(10, 2))) AS Nullable(Decimal(10, 2))) AS "ZERO",
      accurateCast(accurateCast(nullIf("QUANTITY", 0), 'Nullable(Int64)'), 'Nullable(Int64)') AS "NOT_ZERO",
      CAST(CASE WHEN ("QUANTITY" < {p11:Int64}) THEN {p12:String} WHEN ("QUANTITY" < {p13:Int64}) THEN {p14:String} ELSE {p15:String} END AS Nullable(String)) AS "BUCKET",
      accurateCast(CASE "REGION" WHEN {p16:String} THEN {p17:Int64} WHEN {p18:String} THEN {p19:Int64} END, 'Nullable(Int64)') AS "NAMED",
      CAST("QUANTITY" BETWEEN {p20:Int64} AND {p21:Int64} AS Nullable(Bool)) AS "BETWEEN_BOUNDS",
      CAST("REGION" = {p22:String} OR "REGION" = {p23:String} AS Nullable(Bool)) AS "LISTED",
      CAST(NOT ("QUANTITY" = {p24:Int64} OR "QUANTITY" = {p25:Int64}) AS Nullable(Bool)) AS "NOT_LISTED",
      CAST(NOT coalesce("REGION" = {p26:String}, "REGION" IS NULL AND {p26:String} IS NULL) AS Nullable(Bool)) AS "DISTINCT_FROM",
      CAST(("QUANTITY" > {p27:Int64}) AND (NOT (("AMOUNT" < {p28:Int64}) OR ("REGION" = {p29:String}))) AS Nullable(Bool)) AS "BOTH",
      CAST(CAST("QUANTITY" AS Nullable(String)) AS Nullable(String)) AS "TYPED",
      accurateCast(accurateCast(round("AMOUNT", 0), 'Nullable(Int32)'), 'Nullable(Int64)') AS "AS_INTEGER",
      accurateCast(accurateCast(round("AMOUNT", 0), 'Nullable(Int64)'), 'Nullable(Int64)') AS "AS_BIG_INTEGER",
      CAST(CAST("QUANTITY" AS Nullable(Decimal(12, 3))) AS Nullable(Decimal(12, 3))) AS "AS_DECIMAL",
      CAST(CAST("QUANTITY" AS Nullable(Float64)) AS Nullable(Float64)) AS "AS_DOUBLE",
      CAST(CAST("QUANTITY" AS Nullable(Bool)) AS Nullable(Bool)) AS "AS_BOOLEAN",
      CAST(CAST("REGION" AS Nullable(Date32)) AS Nullable(Date32)) AS "AS_DATE",
      CAST(coalesce("REGION" = {p30:String}, "REGION" IS NULL AND {p30:String} IS NULL) AS Nullable(Bool)) AS "NOT_DISTINCT_FROM"
    FROM "menura_1_scan"
  )
SELECT
  "CHOSEN",
  "CHOSEN_TOO",
  "UNLESS",
  "FIRST",
  "DEFAULTED",
  "DEFAULTED_TOO",
  "EITHER",
  "ZERO",
  "NOT_ZERO",
  "BUCKET",
  "NAMED",
  "BETWEEN_BOUNDS",
  "LISTED",
  "NOT_LISTED",
  "DISTINCT_FROM",
  "BOTH",
  "TYPED",
  "AS_INTEGER",
  "AS_BIG_INTEGER",
  "AS_DECIMAL",
  "AS_DOUBLE",
  "AS_BOOLEAN",
  "AS_DATE",
  "NOT_DISTINCT_FROM"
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