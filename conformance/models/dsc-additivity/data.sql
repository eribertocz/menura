CREATE SCHEMA shop;
CREATE TABLE shop.accounts (account_id INTEGER NOT NULL, opened_on DATE NOT NULL, closed_on DATE);
INSERT INTO shop.accounts VALUES (1, DATE '2026-01-01', NULL);
CREATE TABLE shop.orders (order_id INTEGER NOT NULL, customer_id INTEGER NOT NULL, amount DECIMAL(10,2) NOT NULL, refund DECIMAL(10,2) NOT NULL, margin DECIMAL(10,2) NOT NULL);
INSERT INTO shop.orders VALUES (1, 1, 10.50, 0.00, 2.10), (2, 2, 4.25, 1.00, 0.85);
CREATE TABLE shop.balances (account_id INTEGER NOT NULL, snapshot_day DATE NOT NULL, balance DECIMAL(10,2) NOT NULL);
INSERT INTO shop.balances VALUES (1, DATE '2026-01-31', 100.00), (1, DATE '2026-02-28', 120.00);
