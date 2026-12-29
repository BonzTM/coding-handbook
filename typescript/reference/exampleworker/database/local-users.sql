-- Local development and tests only: the passwords are public. PostgreSQL runs
-- this file once, when it creates the database.
CREATE ROLE migrator LOGIN PASSWORD 'migrator';
CREATE ROLE app LOGIN PASSWORD 'app';
ALTER SCHEMA public OWNER TO migrator;

-- Without these lines, app gets "permission denied" on each new table.
SET ROLE migrator;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT USAGE ON SEQUENCES TO app;
