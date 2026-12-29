import { execFile } from "node:child_process";
import path from "node:path";
import { promisify } from "node:util";
import { PostgreSqlContainer } from "@testcontainers/postgresql";

// Keep this tag equal to the image in docker-compose.yml.
const POSTGRES_IMAGE = "postgres:19.0-alpine";
const USERS = path.resolve("database/local-users.sql");

export type TestDatabase = Readonly<{
  /** The user of the service. It cannot change the schema. */
  applicationUrl: string;
  /** The superuser, for the setup and the cleanup of a test. */
  adminUrl: string;
  stop: () => Promise<unknown>;
}>;

export async function startPostgres(): Promise<TestDatabase> {
  const container = await new PostgreSqlContainer(POSTGRES_IMAGE)
    .withResourcesQuota({ memory: 1 })
    .withCopyFilesToContainer([
      { source: USERS, target: "/docker-entrypoint-initdb.d/users.sql" },
    ])
    .start();
  const urlOf = (user: string): string => {
    const url = new URL(container.getConnectionUri());
    url.username = user;
    url.password = user;
    return url.href;
  };
  await migrate(urlOf("migrator"));
  return {
    applicationUrl: urlOf("app"),
    adminUrl: container.getConnectionUri(),
    stop: () => container.stop(),
  };
}

/** Runs the same command as the deployment job. */
export async function migrate(databaseUrl: string): Promise<void> {
  await promisify(execFile)("npm", ["run", "migrate"], {
    env: { ...process.env, DATABASE_URL: databaseUrl },
    timeout: 60_000,
  });
}
