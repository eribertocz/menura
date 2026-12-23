CREATE SCHEMA shop;
CREATE TABLE shop.customers (customer_id VARCHAR NOT NULL, region VARCHAR NOT NULL);
INSERT INTO shop.customers VALUES ('C1', 'EAST'), ('C2', 'WEST'), ('C3', 'NORTH');
CREATE TABLE shop.orders (order_id INTEGER NOT NULL, customer_id VARCHAR NOT NULL, amount DECIMAL(10, 2) NOT NULL);
INSERT INTO shop.orders VALUES (1, 'C1', 10.00), (2, 'C1', 30.00), (3, 'C2', 25.00), (4, 'C3', 5.00);
CREATE TABLE shop.returns (return_id INTEGER NOT NULL, customer_id VARCHAR NOT NULL, amount DECIMAL(10, 2) NOT NULL);
INSERT INTO shop.returns VALUES (1, 'C1', 4.00), (2, 'C2', 6.00);
CREATE TABLE shop.order_lines (line_id INTEGER NOT NULL, customer_id VARCHAR NOT NULL, quantity INTEGER NOT NULL);
INSERT INTO shop.order_lines VALUES (1, 'C1', 2), (2, 'C3', 3);
