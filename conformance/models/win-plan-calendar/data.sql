CREATE SCHEMA shop;
CREATE TABLE shop.days (day DATE NOT NULL);
INSERT INTO shop.days SELECT CAST(d AS DATE) FROM generate_series(DATE '2026-01-01', DATE '2026-06-30', INTERVAL 1 DAY) AS t(d);
CREATE TABLE shop.invoices (invoice_id INTEGER NOT NULL, invoice_date DATE NOT NULL, billed INTEGER NOT NULL);
INSERT INTO shop.invoices VALUES (1, DATE '2026-01-10', 100), (2, DATE '2026-02-05', 20);
CREATE TABLE shop.refunds (refund_id INTEGER NOT NULL, refund_date DATE NOT NULL, amount INTEGER NOT NULL);
INSERT INTO shop.refunds VALUES (1, DATE '2026-03-03', 5), (2, DATE '2026-06-09', 8), (3, DATE '2027-01-01', 9);
