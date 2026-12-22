CREATE SCHEMA a.b;
CREATE TABLE a.b.c (region VARCHAR NOT NULL, amount INTEGER NOT NULL);
INSERT INTO a.b.c VALUES ('north', 10), ('south', 5), ('north', 7);
