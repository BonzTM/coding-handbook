// Applies the migrations. DATABASE_URL must name the user that owns the schema.
import { runner } from "node-pg-migrate";
import pg from "pg";

async function migrate(connectionString) {
  if (!connectionString) throw new Error("DATABASE_URL is not set");
  const client = new pg.Client({ connectionString });
  await client.connect();
  try {
    const { rows } = await client.query(
      "SELECT current_user AS name, has_schema_privilege('public', 'CREATE') AS allowed",
    );
    const [user] = rows;
    if (!user.allowed) {
      throw new Error(
        `the user ${user.name} cannot change the schema; set DATABASE_URL to the address of the migration user`,
      );
    }
    await runner({
      dbClient: client,
      dir: "migrations",
      direction: "up",
      migrationsTable: "pgmigrations",
      checkOrder: true,
    });
  } finally {
    await client.end();
  }
}

try {
  await migrate(process.env.DATABASE_URL);
} catch (error) {
  console.error(`migration failed: ${error.message}`);
  process.exitCode = 1;
}
