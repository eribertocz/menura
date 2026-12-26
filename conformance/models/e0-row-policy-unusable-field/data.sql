CREATE SCHEMA shop;
CREATE TABLE shop.customers (customer_id INTEGER NOT NULL, region VARCHAR NOT NULL, tier VARCHAR NOT NULL);
INSERT INTO shop.customers VALUES (1, 'NORTH', 'gold'), (2, 'SOUTH', 'silver');
CREATE TABLE shop.orders (order_id INTEGER NOT NULL, customer_id INTEGER NOT NULL, amount DECIMAL(10, 2) NOT NULL);
INSERT INTO shop.orders VALUES (1, 1, 10.00), (2, 2, 20.00);
CREATE TABLE shop.stores (store_id INTEGER NOT NULL, city VARCHAR NOT NULL);
INSERT INTO shop.stores VALUES (1, 'La Paz'), (2, 'Sucre');
