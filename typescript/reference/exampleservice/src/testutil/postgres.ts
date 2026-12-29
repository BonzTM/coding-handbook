import { execFile } from "node:child_process";
import { promisify } from "node:util";
import {
  PostgreSqlContainer,
  type StartedPostgreSqlContainer,
} from "@testcontainers/postgresql";

// Keep this tag equal to the image in docker-compose.yml.
const POSTGRES_IMAGE = "postgres:19.0-alpine";

export async function startPostgres(): Promise<StartedPostgreSqlContainer> {
  const container = await new PostgreSqlContainer(POSTGRES_IMAGE)
    .withResourcesQuota({ memory: 1 })
    .start();
  await migrate(container.getConnectionUri());
  return container;
}

/** Runs the same command as the deployment job. */
async function migrate(databaseUrl: string): Promise<void> {
  await promisify(execFile)("npm", ["run", "migrate"], {
    env: { ...process.env, DATABASE_URL: databaseUrl },
    timeout: 60_000,
  });
}
