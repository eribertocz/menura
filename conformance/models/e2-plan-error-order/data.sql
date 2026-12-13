CREATE SCHEMA shop;
CREATE TABLE shop.invoices (invoice_id INTEGER NOT NULL, region VARCHAR NOT NULL, invoice_date DATE NOT NULL, billed INTEGER NOT NULL);
INSERT INTO shop.invoices VALUES (1, 'North', DATE '2026-01-15', 100), (2, 'South', DATE '2026-02-10', 40);
CREATE TABLE shop.balances (account_id INTEGER NOT NULL, period DATE NOT NULL, paid_on DATE NOT NULL, balance INTEGER NOT NULL, paid INTEGER NOT NULL);
INSERT INTO shop.balances VALUES (1, DATE '2026-01-31', DATE '2026-01-20', 100, 10), (1, DATE '2026-02-28', DATE '2026-02-20', 120, 15);
CREATE TABLE shop.members (account_id INTEGER NOT NULL, valid_from DATE NOT NULL, valid_to DATE);
INSERT INTO shop.members VALUES (1, DATE '2026-01-01', NULL);
