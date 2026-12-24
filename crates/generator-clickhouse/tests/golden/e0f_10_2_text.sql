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
      CAST(CAST("REGION" || {p1:String} || "REGION" AS Nullable(String)) AS Nullable(String)) AS "JOINED",
      accurateCast(accurateCast(lengthUTF8("REGION"), 'Nullable(Int64)'), 'Nullable(Int64)') AS "SIZE",
      CAST(CAST(lowerUTF8("REGION") AS Nullable(String)) AS Nullable(String)) AS "LOWERED",
      CAST(CAST(upperUTF8("REGION") AS Nullable(String)) AS Nullable(String)) AS "UPPERED",
      CAST(CAST(trim(BOTH ' ' FROM "REGION") AS Nullable(String)) AS Nullable(String)) AS "TRIMMED",
      CAST(CAST(trim(LEADING ' ' FROM "REGION") AS Nullable(String)) AS Nullable(String)) AS "LEFT_TRIMMED",
      CAST(CAST(trim(TRAILING ' ' FROM "REGION") AS Nullable(String)) AS Nullable(String)) AS "RIGHT_TRIMMED",
      CAST(CAST(leftUTF8("REGION", CASE WHEN "QUANTITY" >= 0 THEN CAST(least("QUANTITY", CAST(lengthUTF8("REGION") AS Int64)) AS Int64) END) AS Nullable(String)) AS Nullable(String)) AS "HEAD",
      CAST(CAST(rightUTF8("REGION", CASE WHEN {p2:Int64} >= 0 THEN CAST(least({p2:Int64}, CAST(lengthUTF8("REGION") AS Int64)) AS Int64) END) AS Nullable(String)) AS Nullable(String)) AS "TAIL",
      CAST(CAST(CASE WHEN "REGION" IS NULL OR {p3:Int64} IS NULL OR {p4:Int64} IS NULL OR {p4:Int64} < 0 THEN NULL ELSE substringUTF8("REGION", CAST(least(greatest(CAST({p3:Int64} AS Int128), 1), CAST(lengthUTF8("REGION") AS Int64) + 1) AS Int64), CAST(least(greatest(CAST({p3:Int64} AS Int128) + {p4:Int64} - greatest(CAST({p3:Int64} AS Int128), 1), 0), CAST(lengthUTF8("REGION") AS Int64)) AS Int64)) END AS Nullable(String)) AS Nullable(String)) AS "PART",
      CAST(CAST(CASE WHEN "REGION" IS NULL OR "QUANTITY" IS NULL THEN NULL ELSE substringUTF8("REGION", CAST(least(greatest(CAST("QUANTITY" AS Int128), 1), CAST(lengthUTF8("REGION") AS Int64) + 1) AS Int64)) END AS Nullable(String)) AS Nullable(String)) AS "REST",
      CAST(CAST(CASE WHEN "REGION" IS NULL OR {p5:String} IS NULL OR {p6:String} IS NULL THEN NULL WHEN {p5:String} = '' THEN "REGION" ELSE replaceAll("REGION", {p5:String}, {p6:String}) END AS Nullable(String)) AS Nullable(String)) AS "REPLACED",
      CAST(CAST(CASE WHEN "REGION" IS NULL OR {p7:String} IS NULL THEN NULL WHEN {p7:String} = '' THEN '' ELSE splitByString(ifNull({p7:String}, ''), ifNull("REGION", ''))[2] END AS Nullable(String)) AS Nullable(String)) AS "SPLIT",
      accurateCast(accurateCast(CASE WHEN {p8:String} = '' AND "REGION" IS NOT NULL THEN 1 ELSE positionUTF8("REGION", {p8:String}) END, 'Nullable(Int64)'), 'Nullable(Int64)') AS "FOUND",
      accurateCast(accurateCast(CASE WHEN {p9:String} = '' AND "REGION" IS NOT NULL THEN 1 ELSE positionUTF8("REGION", {p9:String}) END, 'Nullable(Int64)'), 'Nullable(Int64)') AS "INDEX",
      CAST(CAST(positionUTF8("REGION", {p10:String}) > 0 AS Nullable(Bool)) AS Nullable(Bool)) AS "HAS",
      CAST(CAST(startsWith("REGION", {p11:String}) AS Nullable(Bool)) AS Nullable(Bool)) AS "STARTS",
      CAST(CAST(endsWith("REGION", {p12:String}) AS Nullable(Bool)) AS Nullable(Bool)) AS "ENDS",
      CAST(CAST(match("REGION", concat('(?-s)', {p13:String})) AS Nullable(Bool)) AS Nullable(Bool)) AS "PATTERN",
      CAST("REGION" LIKE replaceAll({p14:String}, '\\', '\\\\') AS Nullable(Bool)) AS "MATCHES",
      CAST("REGION" ILIKE replaceAll({p15:String}, '\\', '\\\\') AS Nullable(Bool)) AS "MATCHES_ANY_CASE",
      CAST("REGION" NOT LIKE replaceAll({p16:String}, '\\', '\\\\') AS Nullable(Bool)) AS "NOT_MATCHES"
    FROM "menura_1_scan"
  )
SELECT
  "JOINED",
  "SIZE",
  "LOWERED",
  "UPPERED",
  "TRIMMED",
  "LEFT_TRIMMED",
  "RIGHT_TRIMMED",
  "HEAD",
  "TAIL",
  "PART",
  "REST",
  "REPLACED",
  "SPLIT",
  "FOUND",
  "INDEX",
  "HAS",
  "STARTS",
  "ENDS",
  "PATTERN",
  "MATCHES",
  "MATCHES_ANY_CASE",
  "NOT_MATCHES"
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