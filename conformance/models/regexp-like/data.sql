CREATE SCHEMA shop;
CREATE TABLE shop.texts (text_id INTEGER NOT NULL, name VARCHAR);
INSERT INTO shop.texts VALUES (1, 'abc'), (2, 'xyz'), (3, '123'), (4, '12a'), (5, 'a' || chr(10) || 'b'), (6, 'é'), (7, '٣'), (8, 'É'), (9, NULL);
