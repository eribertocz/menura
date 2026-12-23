WITH visible_c1 AS (
  SELECT c1.c1_id
  FROM shop.c1 AS c1
  JOIN shop.c2 AS c2 ON c1.c2_id = c2.c2_id
  JOIN shop.c3 AS c3 ON c2.c3_id = c3.c3_id
  WHERE c1.region IN ('NORTH') AND c2.region IN ('NORTH') AND c3.region IN ('NORTH')
)
SELECT
  (SELECT COUNT(h1.h1_id) FROM shop.h1 AS h1 JOIN visible_c1 ON h1.c1_id = visible_c1.c1_id) AS h1_count,
  (SELECT COUNT(h2.h2_id) FROM shop.h2 AS h2 JOIN visible_c1 ON h2.c1_id = visible_c1.c1_id) AS h2_count
