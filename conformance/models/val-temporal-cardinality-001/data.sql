CREATE SCHEMA shop;
CREATE TABLE shop.sales (sale_id INTEGER NOT NULL, customer_id INTEGER NOT NULL, sold_on DATE NOT NULL);
CREATE TABLE shop.customer_versions (customer_id INTEGER NOT NULL, valid_from DATE NOT NULL, valid_to DATE NOT NULL);
