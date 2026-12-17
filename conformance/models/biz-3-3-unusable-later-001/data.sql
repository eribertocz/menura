CREATE SCHEMA shop;
CREATE TABLE shop.customers (customer_id INTEGER NOT NULL, name VARCHAR NOT NULL, region VARCHAR NOT NULL);
INSERT INTO shop.customers VALUES (1, 'Ada', 'NORTH'), (2, 'Bo', 'SOUTH');
CREATE TABLE shop.orders (order_id INTEGER NOT NULL, customer_id VARCHAR NOT NULL, region VARCHAR NOT NULL, order_date DATE NOT NULL, amount DECIMAL(10,2) NOT NULL);
INSERT INTO shop.orders VALUES (1, '1', 'NORTH', DATE '2026-01-05', 10.50), (2, '2', 'SOUTH', DATE '2026-02-07', 4.25);
CREATE TABLE shop.orders_monthly (month_start DATE NOT NULL, total_amount DECIMAL(38,2));
INSERT INTO shop.orders_monthly VALUES (DATE '2026-01-01', 10.50), (DATE '2026-02-01', 4.25);
