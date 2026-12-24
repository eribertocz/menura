WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "ename" AS "ENAME",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "ENAME",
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
      "menura_row"."ENAME" AS "ENAME",
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_filter" AS (
    SELECT
      "DEPTNO",
      "ENAME",
      "JOB",
      "SAL"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" = {p1:Int64}
  ),
  "menura_10_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2",
      "ENAME" AS "dimension_3",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_9_filter"
    GROUP BY 1, 2, 3
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "job",
      "dimension_3" AS "ename",
      "metric_1_component_1" AS "sal"
    FROM "menura_10_aggregate"
  ),
  "menura_12_project" AS (
    SELECT
      "deptno" AS "deptno",
      "job" AS "job",
      "ename" AS "ename",
      "sal" AS "sal"
    FROM "menura_11_project"
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "job" AS "JOB",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_14_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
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
      "menura_row"."JOB" AS "JOB",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_14_filter" AS "menura_row"
    JOIN "menura_18_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_19_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_21_filter" AS (
    SELECT
      "DEPTNO",
      "JOB",
      "SAL"
    FROM "menura_20_semijoin"
    WHERE "DEPTNO" = {p1:Int64}
  ),
  "menura_22_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "JOB" AS "dimension_2",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_21_filter"
    GROUP BY 1, 2
  ),
  "menura_23_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "job",
      "metric_1_component_1" AS "sal"
    FROM "menura_22_aggregate"
  ),
  "menura_24_project" AS (
    SELECT
      "deptno" AS "deptno",
      "job" AS "job",
      CAST(NULL AS Nullable(String)) AS "ename",
      "sal" AS "sal"
    FROM "menura_23_project"
  ),
  "menura_25_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_26_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_25_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_27_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_28_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_29_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_28_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_30_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_27_scan"
    GROUP BY 1
  ),
  "menura_31_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_29_filter"
    GROUP BY 1
  ),
  "menura_32_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."SAL" AS "SAL"
    FROM "menura_26_filter" AS "menura_row"
    JOIN "menura_30_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_31_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_33_filter" AS (
    SELECT
      "DEPTNO",
      "SAL"
    FROM "menura_32_semijoin"
    WHERE "DEPTNO" = {p1:Int64}
  ),
  "menura_34_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      CAST(sumOrNull("SAL") AS Nullable(Decimal(38, 2))) AS "metric_1_component_1"
    FROM "menura_33_filter"
    GROUP BY 1
  ),
  "menura_35_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "sal"
    FROM "menura_34_aggregate"
  ),
  "menura_36_project" AS (
    SELECT
      "deptno" AS "deptno",
      CAST(NULL AS Nullable(String)) AS "job",
      CAST(NULL AS Nullable(String)) AS "ename",
      "sal" AS "sal"
    FROM "menura_35_project"
  ),
  "menura_37_concatenate" AS (
    SELECT
      "deptno",
      "job",
      "ename",
      "sal"
    FROM "menura_12_project"
    UNION ALL
    SELECT
      "deptno",
      "job",
      "ename",
      "sal"
    FROM "menura_24_project"
    UNION ALL
    SELECT
      "deptno",
      "job",
      "ename",
      "sal"
    FROM "menura_36_project"
  ),
  "menura_38_sort" AS (
    SELECT
      "deptno",
      "job",
      "ename",
      "sal"
    FROM "menura_37_concatenate"
    ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST, "ename" ASC NULLS LAST
  )
SELECT
  "deptno",
  "job",
  "ename",
  "sal"
FROM "menura_38_sort"
ORDER BY "deptno" ASC NULLS LAST, "job" ASC NULLS LAST, "ename" ASC NULLS LAST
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