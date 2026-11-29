CREATE SCHEMA shop;
CREATE TABLE shop.sales (sale_id INTEGER NOT NULL, customer_id INTEGER NOT NULL, sold_on DATE NOT NULL, amount INTEGER NOT NULL);
INSERT INTO shop.sales VALUES (1, 1, DATE '2026-01-15', 10), (2, 1, DATE '2026-02-01', 20), (3, 2, DATE '2026-03-10', 80), (4, 3, DATE '2026-03-10', 5);
CREATE TABLE shop.customers (customer_id INTEGER NOT NULL, segment VARCHAR NOT NULL);
INSERT INTO shop.customers VALUES (1, 'RETAIL'), (2, 'CORPORATE');
CREATE TABLE shop.sales_by_customer_day (customer_id INTEGER NOT NULL, sold_day DATE NOT NULL, amount_sum BIGINT NOT NULL);
INSERT INTO shop.sales_by_customer_day VALUES (1, DATE '2026-01-15', 10), (1, DATE '2026-02-01', 20), (2, DATE '2026-03-10', 80), (3, DATE '2026-03-10', 5);
