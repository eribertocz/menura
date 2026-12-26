CREATE SCHEMA shop;
CREATE TABLE shop.payments (payment_id INTEGER NOT NULL, region VARCHAR NOT NULL, amount DECIMAL(10, 2));
INSERT INTO shop.payments VALUES
  (1, 'NORTH', 0.50),
  (2, 'NORTH', 1.50),
  (3, 'NORTH', 2.00),
  (4, 'SOUTH', -1.25),
  (5, 'SOUTH', NULL),
  (6, 'EAST', 0.75);
