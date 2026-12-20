CREATE SCHEMA shop;
CREATE TABLE shop.sales (sale_id INTEGER NOT NULL, street VARCHAR NOT NULL, file_name VARCHAR NOT NULL);
INSERT INTO shop.sales VALUES (1, 'MAIN', 'a'), (2, 'MAIN', 'b'), (3, 'HIGH', 'a');
