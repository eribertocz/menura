WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "dname" AS "DNAME",
      "loc" AS "LOC",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "LOC",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "LOC" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("LOC")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_3_scan"
    WHERE ("DEPTNO" <> {p2:Int64}) AND TRUE
  ),
  "menura_5_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_6_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "loc" AS "LOC"
    FROM "hr"."dept"
  ),
  "menura_7_filter" AS (
    SELECT
      "DEPTNO",
      "LOC"
    FROM "menura_6_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "LOC" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("LOC")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_8_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_scan"
    GROUP BY 1
  ),
  "menura_9_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_7_filter"
    GROUP BY 1
  ),
  "menura_10_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_10_semijoin"
    GROUP BY 1
  ),
  "menura_12_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "payroll"
    FROM "menura_11_aggregate"
  ),
  "menura_13_project" AS (
    SELECT
      "deptno" AS "P.DEPTNO"
    FROM "menura_12_project"
  ),
  "menura_14_join" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "LOC",
      "menura.row_identity",
      "P.DEPTNO"
    FROM "menura_2_filter"
    INNER JOIN "menura_13_project" ON "DEPTNO" = "P.DEPTNO"
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_16_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_15_scan"
    WHERE ("DEPTNO" <> {p2:Int64}) AND TRUE
  ),
  "menura_17_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_18_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "loc" AS "LOC"
    FROM "hr"."dept"
  ),
  "menura_19_filter" AS (
    SELECT
      "DEPTNO",
      "LOC"
    FROM "menura_18_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "LOC" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("LOC")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_20_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_17_scan"
    GROUP BY 1
  ),
  "menura_21_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_19_filter"
    GROUP BY 1
  ),
  "menura_22_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_16_filter" AS "menura_row"
    JOIN "menura_20_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_21_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_23_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_22_semijoin"
    WHERE "JOB" = {p3:String}
  ),
  "menura_24_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1"
    FROM "menura_23_filter"
  ),
  "menura_25_project" AS (
    SELECT
      "dimension_1" AS "deptno"
    FROM "menura_24_project"
  ),
  "menura_26_project" AS (
    SELECT
      "deptno" AS "T.DEPTNO"
    FROM "menura_25_project"
  ),
  "menura_27_join" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "LOC",
      "menura.row_identity",
      "P.DEPTNO",
      "T.DEPTNO"
    FROM "menura_14_join"
    INNER JOIN "menura_26_project" ON "DEPTNO" = "T.DEPTNO"
  ),
  "menura_28_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_29_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_28_scan"
    WHERE ("DEPTNO" <> {p2:Int64}) AND TRUE
  ),
  "menura_30_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_31_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "loc" AS "LOC"
    FROM "hr"."dept"
  ),
  "menura_32_filter" AS (
    SELECT
      "DEPTNO",
      "LOC"
    FROM "menura_31_scan"
    WHERE (CASE WHEN empty({p1:Array(String)}) THEN FALSE WHEN "LOC" IS NULL THEN NULL WHEN has({p1:Array(String)}, assumeNotNull("LOC")) THEN TRUE WHEN has({p1:Array(String)}, NULL) THEN NULL ELSE FALSE END) AND TRUE
  ),
  "menura_33_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_30_scan"
    GROUP BY 1
  ),
  "menura_34_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_32_filter"
    GROUP BY 1
  ),
  "menura_35_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO"
    FROM "menura_29_filter" AS "menura_row"
    JOIN "menura_33_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_34_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_36_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_35_semijoin"
    GROUP BY 1
  ),
  "menura_37_project" AS (
    SELECT
      "dimension_1" AS "MENURA_KEY_1",
      "metric_1_component_1" AS "MENURA_SUBQUERY_VALUE"
    FROM "menura_36_aggregate"
  ),
  "menura_38_project" AS (
    SELECT
      "MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      "MENURA_SUBQUERY_VALUE" AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_37_project"
  ),
  "menura_39_join" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "LOC",
      "menura.row_identity",
      "P.DEPTNO",
      "T.DEPTNO",
      "$1.MENURA_KEY_1",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_27_join"
    LEFT JOIN "menura_38_project" ON "$1.MENURA_KEY_1" = "DEPTNO"
  ),
  "menura_40_project" AS (
    SELECT
      "DEPTNO" AS "DEPTNO",
      "DNAME" AS "DNAME",
      "LOC" AS "LOC",
      "menura.row_identity" AS "menura.row_identity",
      "P.DEPTNO" AS "P.DEPTNO",
      "T.DEPTNO" AS "T.DEPTNO",
      "$1.MENURA_KEY_1" AS "$1.MENURA_KEY_1",
      accurateCast(accurateCast(coalesce(accurateCast("$1.MENURA_SUBQUERY_VALUE", 'Nullable(Int64)'), accurateCast({p4:Int64}, 'Nullable(Int64)')), 'Nullable(Int64)'), 'Nullable(Int64)') AS "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_39_join"
  ),
  "menura_41_deduplicate" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "$1.MENURA_SUBQUERY_VALUE"
    FROM "menura_40_project"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "DNAME", "$1.MENURA_SUBQUERY_VALUE", "menura.row_identity") = 1
  ),
  "menura_42_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "DNAME" AS "dimension_2",
      "$1.MENURA_SUBQUERY_VALUE" AS "dimension_3",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_41_deduplicate"
    GROUP BY 1, 2, 3
  ),
  "menura_43_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "dname",
      "dimension_3" AS "employees",
      "metric_1_component_1" AS "departments"
    FROM "menura_42_aggregate"
  ),
  "menura_44_sort" AS (
    SELECT
      "deptno",
      "dname",
      "employees",
      "departments"
    FROM "menura_43_project"
    ORDER BY "dname" ASC NULLS LAST
  )
SELECT
  "deptno",
  "dname",
  "employees",
  "departments"
FROM "menura_44_sort"
ORDER BY "dname" ASC NULLS LAST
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