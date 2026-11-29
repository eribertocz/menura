CREATE SCHEMA shop;
CREATE TABLE shop.orders (order_id INTEGER NOT NULL, status VARCHAR NOT NULL, metric INTEGER NOT NULL);
INSERT INTO shop.orders VALUES (1, 'OPEN', 10), (2, 'OPEN', 5), (3, 'CLOSED', 7);
