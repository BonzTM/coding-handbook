-- The user of the application. Run this once in each database, as the migration
-- user that owns the schema, before the first migration. The application can then
-- read and write each new table, and it cannot change the schema
-- (csharp/operations/deployment.md, Production Migrations). In production, the
-- password comes from the secret store.
DO $$
BEGIN
    CREATE ROLE app LOGIN PASSWORD 'app';
EXCEPTION
    WHEN duplicate_object OR unique_violation THEN NULL;
END
$$;

ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE, SELECT ON SEQUENCES TO app;
