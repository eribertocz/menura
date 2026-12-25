WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "dname" AS "DNAME",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "menura.row_identity"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "E.DEPTNO"
    FROM "hr"."emp"
  ),
  "menura_4_filter" AS (
    SELECT
      "E.DEPTNO"
    FROM "menura_3_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_5_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_6_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_7_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_6_scan"
    WHERE TRUE AND TRUE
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
      "menura_row"."E.DEPTNO" AS "E.DEPTNO"
    FROM "menura_4_filter" AS "menura_row"
    JOIN "menura_8_related" AS "menura_related" ON "menura_row"."E.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_9_visible" AS "menura_visible" ON "menura_row"."E.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_11_join" AS (
    SELECT
      "DNAME",
      "menura.row_identity"
    FROM "menura_2_filter"
    INNER JOIN "menura_10_semijoin" ON "DEPTNO" = "E.DEPTNO"
  ),
  "menura_12_deduplicate" AS (
    SELECT
      "DNAME"
    FROM "menura_11_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DNAME", "menura.row_identity") = 1
  ),
  "menura_13_aggregate" AS (
    SELECT
      "DNAME" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_12_deduplicate"
    GROUP BY 1
  ),
  "menura_14_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_13_aggregate"
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_14_project"
  ),
  "menura_16_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.measure_1" AS "MENURA.MEASURE_1"
    FROM "menura_15_project"
  ),
  "menura_17_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "dname" AS "DNAME"
    FROM "hr"."dept"
  ),
  "menura_18_filter" AS (
    SELECT
      "DEPTNO",
      "DNAME"
    FROM "menura_17_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_19_scan" AS (
    SELECT
      "deptno" AS "E.DEPTNO",
      "sal" AS "E.SAL"
    FROM "hr"."emp"
  ),
  "menura_20_filter" AS (
    SELECT
      "E.DEPTNO",
      "E.SAL"
    FROM "menura_19_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_21_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_22_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_23_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_22_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_24_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_21_scan"
    GROUP BY 1
  ),
  "menura_25_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_23_filter"
    GROUP BY 1
  ),
  "menura_26_semijoin" AS (
    SELECT
      "menura_row"."E.DEPTNO" AS "E.DEPTNO",
      "menura_row"."E.SAL" AS "E.SAL"
    FROM "menura_20_filter" AS "menura_row"
    JOIN "menura_24_related" AS "menura_related" ON "menura_row"."E.DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_25_visible" AS "menura_visible" ON "menura_row"."E.DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_27_join" AS (
    SELECT
      "DEPTNO",
      "DNAME",
      "E.DEPTNO",
      "E.SAL"
    FROM "menura_18_filter"
    INNER JOIN "menura_26_semijoin" ON "DEPTNO" = "E.DEPTNO"
  ),
  "menura_28_project" AS (
    SELECT
      "DNAME" AS "dimension_1",
      "E.SAL" AS "dimension_2"
    FROM "menura_27_join"
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.value_2_1"
    FROM "menura_28_project"
  ),
  "menura_30_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.value_2_1" AS "MENURA.VALUE_2_1"
    FROM "menura_29_project"
  ),
  "menura_31_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1",
      CAST(sumOrNull("MENURA.VALUE_2_1") AS Nullable(Decimal(38, 2))) AS "metric_2_component_1"
    FROM "menura_30_project"
    GROUP BY 1
  ),
  "menura_32_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "metric_1_component_1" AS "metric_1_component_1",
      "metric_2_component_1" AS "metric_2_component_1"
    FROM "menura_31_aggregate"
  ),
  "menura_33_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "metric_1_component_1" AS "menura.raw_1",
      "metric_2_component_1" AS "menura.raw_2"
    FROM "menura_32_project"
  ),
  "menura_34_project" AS (
    SELECT
      "menura.key_1" AS "$RAW.MENURA.KEY_1",
      "menura.raw_1" AS "$RAW.MENURA.RAW_1",
      "menura.raw_2" AS "$RAW.MENURA.RAW_2"
    FROM "menura_33_project"
  ),
  "menura_35_join" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.RAW_1",
      "$RAW.MENURA.RAW_2"
    FROM "menura_16_project"
    CROSS JOIN "menura_34_project"
    WHERE coalesce("MENURA.KEY_1" = "$RAW.MENURA.KEY_1", "MENURA.KEY_1" IS NULL AND "$RAW.MENURA.KEY_1" IS NULL)
  ),
  "menura_36_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "$RAW.MENURA.RAW_1" AS "dimension_2",
      "$RAW.MENURA.RAW_2" AS "dimension_3",
      "MENURA.MEASURE_1" AS "dimension_4"
    FROM "menura_35_join"
  ),
  "menura_37_project" AS (
    SELECT
      "dimension_1" AS "dname",
      "dimension_2" AS "joined_rows",
      "dimension_3" AS "raw_sal",
      "dimension_4" AS "departments"
    FROM "menura_36_project"
  ),
  "menura_38_sort" AS (
    SELECT
      "dname",
      "joined_rows",
      "raw_sal",
      "departments"
    FROM "menura_37_project"
    ORDER BY "dname" ASC NULLS LAST
  )
SELECT
  "dname",
  "joined_rows",
  "raw_sal",
  "departments"
FROM "menura_38_sort"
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