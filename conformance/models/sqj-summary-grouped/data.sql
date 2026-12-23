CREATE SCHEMA shop;
CREATE TABLE shop.orders (order_id INTEGER NOT NULL, customer_id INTEGER NOT NULL, store_id INTEGER NOT NULL, status VARCHAR NOT NULL, ordered_on DATE NOT NULL, amount INTEGER NOT NULL);
INSERT INTO shop.orders VALUES (1, 1, 1, 'OPEN', DATE '2026-01-10', 10), (2, 1, 2, 'OPEN', DATE '2026-01-10', 20), (3, 1, 1, 'OPEN', DATE '2026-01-10', 5), (4, 2, 1, 'OPEN', DATE '2026-02-05', 30), (5, 2, 2, 'CLOSED', DATE '2026-02-05', 40), (6, 3, 2, 'OPEN', DATE '2026-02-05', 7);
CREATE TABLE shop.customers (id INTEGER NOT NULL, region VARCHAR NOT NULL);
INSERT INTO shop.customers VALUES (1, 'NORTH'), (2, 'SOUTH'), (3, 'NORTH');
CREATE TABLE shop.stores (id INTEGER NOT NULL, city VARCHAR NOT NULL);
INSERT INTO shop.stores VALUES (1, 'LIMA'), (2, 'CUSCO');
CREATE TABLE shop.orders_by_customer_day (customer_id INTEGER NOT NULL, status VARCHAR NOT NULL, ordered_day DATE NOT NULL, revenue_sum BIGINT NOT NULL);
INSERT INTO shop.orders_by_customer_day VALUES (1, 'OPEN', DATE '2026-01-10', 35), (2, 'OPEN', DATE '2026-02-05', 30), (2, 'CLOSED', DATE '2026-02-05', 40), (3, 'OPEN', DATE '2026-02-05', 7);
