WITH
  "menura_1_scan" AS (
    SELECT
      "deptno" AS "DEPTNO",
      "empno" AS "EMPNO",
      "sal" AS "SAL",
      ROW_NUMBER() OVER () AS "menura.row_identity"
    FROM "hr"."emp"
  ),
  "menura_2_scan" AS (
    SELECT
      "deptno" AS "D.DEPTNO",
      "head" AS "D.HEAD",
      "loc" AS "D.LOC",
      ROW_NUMBER() OVER () AS "D.menura.row_identity"
    FROM "hr"."dept"
  ),
  "menura_3_join" AS (
    SELECT
      "DEPTNO",
      "EMPNO",
      "SAL",
      "menura.row_identity",
      "D.DEPTNO",
      "D.HEAD",
      "D.LOC",
      "D.menura.row_identity"
    FROM "menura_1_scan"
    INNER JOIN "menura_2_scan" ON ("DEPTNO" = "D.DEPTNO") AND ("D.HEAD" = "EMPNO")
  ),
  "menura_4_aggregate" AS (
    SELECT
      "D.LOC" AS "dimension_1",
      CAST(SUM("SAL") AS DECIMAL(38,2)) AS "metric_1_component_1",
      CAST(COUNT(*) AS BIGINT) AS "metric_2_component_1"
    FROM "menura_3_join"
    GROUP BY 1
  ),
  "menura_5_project" AS (
    SELECT
      "dimension_1" AS "loc",
      "metric_1_component_1" AS "sal",
      "metric_2_component_1" AS "departments"
    FROM "menura_4_aggregate"
  ),
  "menura_6_sort" AS (
    SELECT
      "loc",
      "sal",
      "departments"
    FROM "menura_5_project"
    ORDER BY "loc" ASC NULLS LAST
  )
SELECT
  "loc",
  "sal",
  "departments"
FROM "menura_6_sort"
ORDER BY "loc" ASC NULLS LAST