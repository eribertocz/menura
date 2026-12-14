CREATE SCHEMA shop;
CREATE TABLE shop.scores (score_id INTEGER NOT NULL, team VARCHAR NOT NULL, player VARCHAR NOT NULL, score DOUBLE);
INSERT INTO shop.scores VALUES (1, 'RED', 'ann', 'NaN'), (2, 'RED', 'bob', 'NaN'), (3, 'BLUE', 'cid', 2.0), (4, 'BLUE', 'dan', 1.0), (5, 'GREEN', 'eve', NULL), (6, 'GOLD', 'fay', 5.0), (7, 'BLUE', 'gil', 2.0), (8, 'GREEN', 'hal', NULL);
