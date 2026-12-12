CREATE TABLE IF NOT EXISTS readings (sensor INTEGER PRIMARY KEY, degrees REAL);
INSERT OR REPLACE INTO readings VALUES (1, 21.4), (2, 21.6), (3, 22.1), (4, 22.3);
SELECT sensor, degrees FROM readings ORDER BY degrees DESC;
