WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
    FROM "menura_1_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_3_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_4_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_5_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_4_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_6_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_8_semijoin"
    GROUP BY 1, 2
  ),
  "menura_10_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "dimension_2" AS "dimension_2",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_9_aggregate"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2",
      "metric_1_component_1" AS "menura.measure_1"
    FROM "menura_10_project"
  ),
  "menura_12_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.key_2" AS "MENURA.KEY_2",
      "menura.measure_1" AS "MENURA.MEASURE_1"
    FROM "menura_11_project"
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB"
    FROM "hr"."emp"
  ),
  "menura_14_filter" AS (
    SELECT
      "DEPTNO",
      "JOB"
    FROM "menura_13_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_15_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_16_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_17_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_16_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_18_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_15_scan"
    GROUP BY 1
  ),
  "menura_19_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_17_filter"
    GROUP BY 1
  ),
  "menura_20_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."JOB" AS "JOB"
    FROM "menura_14_filter" AS "menura_row"
    JOIN "menura_18_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_19_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_21_project" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2"
    FROM "menura_20_semijoin"
  ),
  "menura_22_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2"
    FROM "menura_21_project"
  ),
  "menura_23_project" AS (
    SELECT
      "menura.key_1" AS "MENURA.KEY_1",
      "menura.key_2" AS "MENURA.KEY_2"
    FROM "menura_22_project"
  ),
  "menura_24_aggregate" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "MENURA.KEY_2" AS "dimension_2",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_23_project"
    GROUP BY 1, 2
  ),
  "menura_25_project" AS (
    SELECT
      "dimension_1" AS "dimension_1",
      "dimension_2" AS "dimension_2",
      "metric_1_component_1" AS "metric_1_component_1"
    FROM "menura_24_aggregate"
  ),
  "menura_26_project" AS (
    SELECT
      "dimension_1" AS "menura.key_1",
      "dimension_2" AS "menura.key_2",
      "metric_1_component_1" AS "menura.raw_1"
    FROM "menura_25_project"
  ),
  "menura_27_project" AS (
    SELECT
      "menura.key_1" AS "$RAW.MENURA.KEY_1",
      "menura.key_2" AS "$RAW.MENURA.KEY_2",
      "menura.raw_1" AS "$RAW.MENURA.RAW_1"
    FROM "menura_26_project"
  ),
  "menura_28_join" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.KEY_2",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.KEY_2",
      "$RAW.MENURA.RAW_1"
    FROM "menura_12_project"
    CROSS JOIN "menura_27_project"
    WHERE (coalesce("MENURA.KEY_1" = "$RAW.MENURA.KEY_1", "MENURA.KEY_1" IS NULL AND "$RAW.MENURA.KEY_1" IS NULL)) AND (coalesce("MENURA.KEY_2" = "$RAW.MENURA.KEY_2", "MENURA.KEY_2" IS NULL AND "$RAW.MENURA.KEY_2" IS NULL))
  ),
  "menura_29_filter" AS (
    SELECT
      "MENURA.KEY_1",
      "MENURA.KEY_2",
      "MENURA.MEASURE_1",
      "$RAW.MENURA.KEY_1",
      "$RAW.MENURA.KEY_2",
      "$RAW.MENURA.RAW_1"
    FROM "menura_28_join"
    WHERE "$RAW.MENURA.RAW_1" > {p1:Int64}
  ),
  "menura_30_project" AS (
    SELECT
      "MENURA.KEY_1" AS "dimension_1",
      "MENURA.KEY_2" AS "dimension_2",
      "MENURA.MEASURE_1" AS "dimension_3",
      "$RAW.MENURA.RAW_1" AS "dimension_4"
    FROM "menura_29_filter"
  ),
  "menura_31_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "job",
      "dimension_3" AS "payroll",
      "dimension_4" AS "staff"
    FROM "menura_30_project"
  ),
  "menura_32_sort" AS (
    SELECT
      "deptno",
      "job",
      "payroll",
      "staff"
    FROM "menura_31_project"
    ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST
  )
SELECT
  "deptno",
  "job",
  "payroll",
  "staff"
FROM "menura_32_sort"
ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST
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