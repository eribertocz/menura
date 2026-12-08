CREATE SCHEMA shop;
CREATE TABLE shop.customers (customer_id INTEGER NOT NULL, region VARCHAR NOT NULL);
INSERT INTO shop.customers VALUES (1, 'north'), (2, 'south'), (3, 'north'), (4, 'east');
CREATE TABLE shop.visits (visit_id INTEGER NOT NULL, customer_id INTEGER NOT NULL);
INSERT INTO shop.visits VALUES (10, 1), (11, 1), (12, 2), (13, 3);
CREATE TABLE shop.profiles (customer_id INTEGER NOT NULL, tier VARCHAR NOT NULL, points INTEGER NOT NULL);
INSERT INTO shop.profiles VALUES (1, 'gold', 100), (2, 'silver', 40), (3, 'gold', 60);
