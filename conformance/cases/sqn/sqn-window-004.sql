WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "ename" AS "ENAME",
      "sal" AS "SAL"
    FROM "hr"."emp"
  ),
  "menura_2_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME",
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
      COUNT(*) AS "menura.rows"
    FROM "menura_3_scan"
    GROUP BY 1
  ),
  "menura_7_visible" AS (
    SELECT
      "DEPTNO" AS "menura.key_1",
      COUNT(*) AS "menura.rows"
    FROM "menura_5_filter"
    GROUP BY 1
  ),
  "menura_8_semijoin" AS (
    SELECT
      "menura_row".*
    FROM "menura_2_filter" AS "menura_row"
    JOIN "menura_6_related" AS "menura_related" ON "menura_row"."DEPTNO" = "menura_related"."menura.key_1"
    LEFT JOIN "menura_7_visible" AS "menura_visible" ON "menura_row"."DEPTNO" = "menura_visible"."menura.key_1"
    WHERE "menura_related"."menura.rows" = "menura_visible"."menura.rows"
  ),
  "menura_9_filter" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "ENAME",
      "SAL"
    FROM "menura_8_semijoin"
    WHERE "DEPTNO" = CAST($1 AS BIGINT)
  ),
  "menura_10_project" AS (
    SELECT
      "ENAME" AS "dimension_1",
      "SAL" AS "dimension_2",
      "EMPNO" AS "dimension_3",
      "SAL" AS "dimension_4",
      "EMPNO" AS "dimension_5"
    FROM "menura_9_filter"
  ),
  "menura_11_project" AS (
    SELECT
      "dimension_1" AS "ename",
      "dimension_2" AS "sal",
      "dimension_3" AS "menura.order_1",
      "dimension_4" AS "menura.window_input_1",
      "dimension_5" AS "menura.window_input_2"
    FROM "menura_10_project"
  ),
  "menura_12_windowfunctions" AS (
    SELECT
      "ename",
      "sal",
      "menura.order_1",
      "menura.window_input_1",
      "menura.window_input_2",
      CAST(SUM("menura.window_input_1") OVER (ORDER BY "menura.window_input_1" ASC NULLS LAST, "menura.window_input_2" ASC NULLS LAST ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS DECIMAL(38,2)) AS "MENURA.WINDOW_1",
      CAST(SUM("menura.window_input_1") OVER (ORDER BY "menura.window_input_1" ASC NULLS LAST, "menura.window_input_2" ASC NULLS LAST ROWS BETWEEN CAST($2 AS BIGINT) PRECEDING AND CURRENT ROW) AS DECIMAL(38,2)) AS "MENURA.WINDOW_2",
      CAST(SUM("menura.window_input_1") OVER (ORDER BY "menura.window_input_1" ASC NULLS LAST, "menura.window_input_2" ASC NULLS LAST ROWS BETWEEN CAST($3 AS BIGINT) PRECEDING AND CAST($4 AS BIGINT) FOLLOWING) AS DECIMAL(38,2)) AS "MENURA.WINDOW_3",
      CAST(COUNT(*) OVER (ORDER BY "menura.window_input_1" ASC NULLS LAST RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS BIGINT) AS "MENURA.WINDOW_4",
      CAST(MAX("menura.window_input_1") OVER (ORDER BY "menura.window_input_1" ASC NULLS LAST) AS DECIMAL(7,2)) AS "MENURA.WINDOW_5"
    FROM "menura_11_project"
  ),
  "menura_13_project" AS (
    SELECT
      "ename" AS "ENAME",
      "menura.order_1" AS "MENURA.ORDER_1",
      "MENURA.WINDOW_1" AS "MENURA.WINDOW_1",
      "MENURA.WINDOW_2" AS "MENURA.WINDOW_2",
      "MENURA.WINDOW_3" AS "MENURA.WINDOW_3",
      "MENURA.WINDOW_4" AS "MENURA.WINDOW_4",
      "MENURA.WINDOW_5" AS "MENURA.WINDOW_5",
      "sal" AS "SAL"
    FROM "menura_12_windowfunctions"
  ),
  "menura_14_project" AS (
    SELECT
      "ENAME" AS "dimension_1",
      "SAL" AS "dimension_2",
      "MENURA.WINDOW_1" AS "dimension_3",
      "MENURA.WINDOW_2" AS "dimension_4",
      "MENURA.WINDOW_3" AS "dimension_5",
      "MENURA.WINDOW_4" AS "dimension_6",
      "MENURA.WINDOW_5" AS "dimension_7",
      "MENURA.ORDER_1" AS "dimension_8"
    FROM "menura_13_project"
  ),
  "menura_15_project" AS (
    SELECT
      "dimension_1" AS "ename",
      "dimension_2" AS "sal",
      "dimension_3" AS "running",
      "dimension_4" AS "pair",
      "dimension_5" AS "moving",
      "dimension_6" AS "peers",
      "dimension_7" AS "default_frame",
      "dimension_8" AS "menura.order_1"
    FROM "menura_14_project"
  ),
  "menura_16_sort" AS (
    SELECT
      "ename",
      "sal",
      "running",
      "pair",
      "moving",
      "peers",
      "default_frame",
      "menura.order_1"
    FROM "menura_15_project"
    ORDER BY "sal" ASC NULLS LAST, "menura.order_1" ASC NULLS LAST
  )
SELECT
  "ename",
  "sal",
  "running",
  "pair",
  "moving",
  "peers",
  "default_frame"
FROM "menura_16_sort"
ORDER BY "sal" ASC NULLS LAST, "menura.order_1" ASC NULLS LAST