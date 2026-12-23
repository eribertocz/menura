SELECT COUNT(sales.sale_id) AS sale_count
FROM shop.sales AS sales
JOIN shop.l1a AS l1a ON sales.l1a_id = l1a.l1a_id
JOIN shop.l1b AS l1b ON sales.l1b_id = l1b.l1b_id
JOIN shop.l2a AS l1a_l2a ON l1a.l2a_id = l1a_l2a.l2a_id
JOIN shop.l2b AS l1a_l2b ON l1a.l2b_id = l1a_l2b.l2b_id
JOIN shop.l2a AS l1b_l2a ON l1b.l2a_id = l1b_l2a.l2a_id
JOIN shop.l2b AS l1b_l2b ON l1b.l2b_id = l1b_l2b.l2b_id
WHERE (SELECT region FROM shop.last WHERE last_id = l1a_l2a.last_id) IN ('NORTH')
  AND (SELECT region FROM shop.last WHERE last_id = l1a_l2b.last_id) IN ('NORTH')
  AND (SELECT region FROM shop.last WHERE last_id = l1b_l2a.last_id) IN ('NORTH')
  AND (SELECT region FROM shop.last WHERE last_id = l1b_l2b.last_id) IN ('NORTH')
