WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "menura.row_identity"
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
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."menura.row_identity" AS "menura.row_identity"
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_scan" AS (
    SELECT
      "age" AS "P.AGE",
      "empno" AS "P.EMPNO",
      "species" AS "P.SPECIES",
      ROW_NUMBER() OVER () AS "P.menura.row_identity"
    FROM "hr"."pet"
  ),
  "menura_10_scan" AS (
    SELECT
      "empno" AS "EMPNO"
    FROM "hr"."emp"
  ),
  "menura_11_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_12_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME"
    FROM "menura_11_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_13_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_14_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_13_scan"
    GROUP BY 1
  ),
  "menura_15_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_16_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."ENAME" AS "ENAME"
    FROM "menura_12_filter" AS "menura_row"
    JOIN "menura_14_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_15_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_17_related" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_10_scan"
    GROUP BY 1
  ),
  "menura_18_visible" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_16_semijoin"
    GROUP BY 1
  ),
  "menura_19_semijoin" AS (
    SELECT
      "menura_row"."P.AGE" AS "P.AGE",
      "menura_row"."P.EMPNO" AS "P.EMPNO",
      "menura_row"."P.SPECIES" AS "P.SPECIES",
      "menura_row"."P.menura.row_identity" AS "P.menura.row_identity"
    FROM "menura_9_scan" AS "menura_row"
    JOIN "menura_17_related" AS "menura_related" ON "menura_row"."P.EMPNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_18_visible" AS "menura_visible" ON "menura_row"."P.EMPNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_20_join" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "P.AGE",
      "P.SPECIES",
      "P.menura.row_identity"
    FROM "menura_8_semijoin"
    LEFT JOIN "menura_19_semijoin" ON "P.EMPNO" = "EMPNO"
  ),
  "menura_21_deduplicate" AS (
    SELECT
      "DEPTNO",
      "P.SPECIES"
    FROM "menura_20_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "P.SPECIES", "menura.row_identity") = 1
  ),
  "menura_22_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "P.SPECIES" AS "dimension_2",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_21_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_23_deduplicate" AS (
    SELECT
      "DEPTNO",
      "P.AGE",
      "P.SPECIES"
    FROM "menura_20_join"
    WHERE "P.menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "P.SPECIES", "P.menura.row_identity") = 1
  ),
  "menura_24_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      "P.SPECIES" AS "dimension_2",
      accurateCast(sumOrNull(toInt256("P.AGE")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_23_deduplicate"
    GROUP BY 1, 2
  ),
  "menura_25_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_22_aggregate"
  ),
  "menura_26_present" AS (
    SELECT
      "dimension_1",
      "dimension_2",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_24_aggregate"
  ),
  "menura_27_keys" AS (
    SELECT
      "dimension_1",
      "dimension_2"
    FROM "menura_22_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1",
      "dimension_2"
    FROM "menura_24_aggregate"
  ),
  "menura_28_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      "menura_keys"."dimension_2" AS "dimension_2",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_27_keys" AS "menura_keys"
    LEFT JOIN "menura_25_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1") AND isNotDistinctFrom("menura_keys"."dimension_2", "menura_branch_1"."dimension_2")
    LEFT JOIN "menura_26_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1") AND isNotDistinctFrom("menura_keys"."dimension_2", "menura_branch_2"."dimension_2")
  ),
  "menura_29_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "dimension_2" AS "species",
      "metric_1_component_1" AS "n",
      "metric_2_component_1" AS "age"
    FROM "menura_28_stitch"
  ),
  "menura_30_project" AS (
    SELECT
      "deptno" AS "deptno",
      "species" AS "species",
      accurateCast({p1:Int64}, 'Nullable(Int64)') AS "g",
      "n" AS "n",
      "age" AS "age"
    FROM "menura_29_project"
  ),
  "menura_31_scan" AS (
    SELECT
      "age" AS "P.AGE",
      "empno" AS "P.EMPNO",
      ROW_NUMBER() OVER () AS "P.menura.row_identity"
    FROM "hr"."pet"
  ),
  "menura_32_scan" AS (
    SELECT
      "empno" AS "EMPNO"
    FROM "hr"."emp"
  ),
  "menura_33_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME"
    FROM "hr"."emp"
  ),
  "menura_34_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME"
    FROM "menura_33_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_35_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_36_scan" AS (
    SELECT
      "deptno" AS "DEPTNO"
    FROM "hr"."dept"
  ),
  "menura_37_filter" AS (
    SELECT
      "DEPTNO"
    FROM "menura_36_scan"
    WHERE TRUE AND TRUE
  ),
  "menura_38_related" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_35_scan"
    GROUP BY 1
  ),
  "menura_39_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_37_filter"
    GROUP BY 1
  ),
  "menura_40_semijoin" AS (
    SELECT
      "menura_row"."DEPTNO" AS "DEPTNO",
      "menura_row"."EMPNO" AS "EMPNO",
      "menura_row"."ENAME" AS "ENAME"
    FROM "menura_34_filter" AS "menura_row"
    JOIN "menura_38_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_39_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_41_related" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_32_scan"
    GROUP BY 1
  ),
  "menura_42_visible" AS (
    SELECT
      "EMPNO" AS "menura.key_1",
      coalesce(count(), 0) AS "menura.rows"
    FROM "menura_40_semijoin"
    GROUP BY 1
  ),
  "menura_43_semijoin" AS (
    SELECT
      "menura_row"."P.AGE" AS "P.AGE",
      "menura_row"."P.EMPNO" AS "P.EMPNO",
      "menura_row"."P.menura.row_identity" AS "P.menura.row_identity"
    FROM "menura_31_scan" AS "menura_row"
    JOIN "menura_41_related" AS "menura_related" ON "menura_row"."P.EMPNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_42_visible" AS "menura_visible" ON "menura_row"."P.EMPNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_44_join" AS (
    SELECT
      "DEPTNO",
      "menura.row_identity",
      "P.AGE",
      "P.menura.row_identity"
    FROM "menura_8_semijoin"
    LEFT JOIN "menura_43_semijoin" ON "P.EMPNO" = "EMPNO"
  ),
  "menura_45_deduplicate" AS (
    SELECT
      "DEPTNO"
    FROM "menura_44_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "menura.row_identity") = 1
  ),
  "menura_46_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_45_deduplicate"
    GROUP BY 1
  ),
  "menura_47_deduplicate" AS (
    SELECT
      "DEPTNO",
      "P.AGE"
    FROM "menura_44_join"
    WHERE "P.menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "DEPTNO", "P.menura.row_identity") = 1
  ),
  "menura_48_aggregate" AS (
    SELECT
      "DEPTNO" AS "dimension_1",
      accurateCast(sumOrNull(toInt256("P.AGE")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_47_deduplicate"
    GROUP BY 1
  ),
  "menura_49_present" AS (
    SELECT
      "dimension_1",
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_46_aggregate"
  ),
  "menura_50_present" AS (
    SELECT
      "dimension_1",
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_48_aggregate"
  ),
  "menura_51_keys" AS (
    SELECT
      "dimension_1"
    FROM "menura_46_aggregate"
    UNION DISTINCT
    SELECT
      "dimension_1"
    FROM "menura_48_aggregate"
  ),
  "menura_52_stitch" AS (
    SELECT
      "menura_keys"."dimension_1" AS "dimension_1",
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_51_keys" AS "menura_keys"
    LEFT JOIN "menura_49_present" AS "menura_branch_1" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_1"."dimension_1")
    LEFT JOIN "menura_50_present" AS "menura_branch_2" ON isNotDistinctFrom("menura_keys"."dimension_1", "menura_branch_2"."dimension_1")
  ),
  "menura_53_project" AS (
    SELECT
      "dimension_1" AS "deptno",
      "metric_1_component_1" AS "n",
      "metric_2_component_1" AS "age"
    FROM "menura_52_stitch"
  ),
  "menura_54_project" AS (
    SELECT
      "deptno" AS "deptno",
      CAST(NULL AS Nullable(String)) AS "species",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "g",
      "n" AS "n",
      "age" AS "age"
    FROM "menura_53_project"
  ),
  "menura_55_deduplicate" AS (
    SELECT
      TRUE AS "menura.row"
    FROM "menura_44_join"
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "menura.row_identity") = 1
  ),
  "menura_56_aggregate" AS (
    SELECT
      accurateCast(coalesce(count(), 0), 'Nullable(Int64)') AS "metric_1_component_1"
    FROM "menura_55_deduplicate"
  ),
  "menura_57_deduplicate" AS (
    SELECT
      "P.AGE"
    FROM "menura_44_join"
    WHERE "P.menura.row_identity" IS NOT NULL
    QUALIFY ROW_NUMBER() OVER (PARTITION BY "P.menura.row_identity") = 1
  ),
  "menura_58_aggregate" AS (
    SELECT
      accurateCast(sumOrNull(toInt256("P.AGE")), 'Nullable(Int128)') AS "metric_2_component_1"
    FROM "menura_57_deduplicate"
  ),
  "menura_59_present" AS (
    SELECT
      "metric_1_component_1",
      TRUE AS "menura.present"
    FROM "menura_56_aggregate"
  ),
  "menura_60_present" AS (
    SELECT
      "metric_2_component_1",
      TRUE AS "menura.present"
    FROM "menura_58_aggregate"
  ),
  "menura_61_stitch" AS (
    SELECT
      CASE WHEN "menura_branch_1"."menura.present" THEN "menura_branch_1"."metric_1_component_1" ELSE accurateCast(toInt64(0), 'Nullable(Int64)') END AS "metric_1_component_1",
      CASE WHEN "menura_branch_2"."menura.present" THEN "menura_branch_2"."metric_2_component_1" ELSE NULL END AS "metric_2_component_1"
    FROM "menura_59_present" AS "menura_branch_1"
    LEFT JOIN "menura_60_present" AS "menura_branch_2" ON TRUE
  ),
  "menura_62_project" AS (
    SELECT
      "metric_1_component_1" AS "n",
      "metric_2_component_1" AS "age"
    FROM "menura_61_stitch"
  ),
  "menura_63_project" AS (
    SELECT
      accurateCast(NULL, 'Nullable(Int32)') AS "deptno",
      CAST(NULL AS Nullable(String)) AS "species",
      accurateCast({p2:Int64}, 'Nullable(Int64)') AS "g",
      "n" AS "n",
      "age" AS "age"
    FROM "menura_62_project"
  ),
  "menura_64_concatenate" AS (
    SELECT
      "deptno",
      "species",
      "g",
      "n",
      "age"
    FROM "menura_30_project"
    UNION ALL
    SELECT
      "deptno",
      "species",
      "g",
      "n",
      "age"
    FROM "menura_54_project"
    UNION ALL
    SELECT
      "deptno",
      "species",
      "g",
      "n",
      "age"
    FROM "menura_63_project"
  ),
  "menura_65_sort" AS (
    SELECT
      "deptno",
      "species",
      "g",
      "n",
      "age"
    FROM "menura_64_concatenate"
    ORDER BY "deptno" ASC NULLS LAST, "species" ASC NULLS LAST, "g" ASC NULLS LAST
  )
SELECT
  "deptno",
  "species",
  "g",
  "n",
  "age"
FROM "menura_65_sort"
ORDER BY "deptno" ASC NULLS LAST, "species" ASC NULLS LAST, "g" ASC NULLS LAST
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