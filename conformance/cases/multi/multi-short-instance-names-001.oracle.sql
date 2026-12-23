SELECT k6.label AS label, COUNT(k0.k0_id) AS k0_count
FROM shop.k0 AS k0
LEFT JOIN shop.k1 AS k1 ON k0.k1_id = k1.k1_id
LEFT JOIN shop.k2 AS k2 ON k1.k2_id = k2.k2_id
LEFT JOIN shop.k3 AS k3 ON k2.k3_id = k3.k3_id
LEFT JOIN shop.k4 AS k4 ON k3.k4_id = k4.k4_id
LEFT JOIN shop.k5 AS k5 ON k4.k5_id = k5.k5_id
LEFT JOIN shop.k6 AS k6 ON k5.k6_id = k6.k6_id
GROUP BY k6.label
