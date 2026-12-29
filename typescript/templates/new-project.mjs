// Creates a project from a reference package and the shared templates.
// Usage: node new-project.mjs <service|worker|frontend|package> <name> <directory> [--suite]
// With --suite, the directory is <repository>/services/<name>. The workflows go
// to the root of the repository.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const handbook = path.resolve(import.meta.dirname, "..");
const PACKAGE_FILES = [
  "AGENTS.md",
  "CHANGELOG.md",
  "CONTRIBUTING.md",
  "README.md",
  "SECURITY.md",
  "release-version.mjs",
  ".github/",
];
// The template destinations that each shape uses. A trailing slash is a folder.
const shapes = {
  service: {
    source: "exampleservice",
    uses: ["", "deploy/", "docs/"],
    identity: [
      [".env.example", /^(OTEL_SERVICE_NAME=).*$/m],
      [".env.example", /^(AUTH_AUDIENCE=).*$/m],
      ["local-identity/get_token.py", /^(AUDIENCE = ")[^"]+/m],
      [
        "local-identity/suite-realm.json",
        /("included\.custom\.audience": ")[^"]+/,
      ],
      ["src/config/index.ts", /(OTEL_SERVICE_NAME: .*\.default\(")[^"]+/],
    ],
  },
  worker: {
    source: "exampleworker",
    uses: [...PACKAGE_FILES, "Dockerfile", "deploy/", "docs/"],
    identity: [
      [".env.example", /^(OTEL_SERVICE_NAME=).*$/m],
      ["src/config/index.ts", /(OTEL_SERVICE_NAME: .*\.default\(")[^"]+/],
      ["src/messaging/consumer-name.ts", /(CONSUMER_NAME = ")[^"]+/],
      ["src/telemetry/instruments.ts", /(SCOPE = ")[^"]+/],
    ],
  },
  frontend: { source: "examplefrontend", uses: PACKAGE_FILES },
  package: { source: undefined, uses: PACKAGE_FILES },
};
// Files with the name of the reference in them. The project gets its own.
const FROM_TEMPLATES = new Set(["README.md", "docker-compose.yml"]);
// A package has no reference. It starts from these templates and one module.
const TOOL_FILES =
  /^(package\.json|tsconfig.*|check-imports\.mjs|eslint\.config\.mjs|vitest\.config\.mjs|\.npmrc|\.prettier.*|\.editorconfig|\.gitignore|\.nvmrc|Makefile)$/;

function main() {
  const [shape, name, directory, option] = process.argv.slice(2);
  const plan = shapes[shape];
  const valid = /^[a-z][a-z0-9-]{0,62}$/.test(name ?? "");
  const suite = option === "--suite";
  if (!plan || !directory || !valid || (option && !suite)) {
    throw new Error(
      "usage: new-project.mjs <service|worker|frontend|package> <kebab-case-name> <directory> [--suite]",
    );
  }
  const target = path.resolve(directory);
  if (suite && !target.endsWith(path.join("services", name))) {
    throw new Error(`a suite keeps the project in services/${name}`);
  }
  if (fs.existsSync(target) && fs.readdirSync(target).length > 0) {
    throw new Error(`${target} is not empty`);
  }
  if (plan.source) copyReference(plan.source, target);
  copyTemplates(plan, target, name);
  if (!plan.source) writePackage(target);
  rename(target, name);
  if (plan.identity) renameIdentity(target, name, plan.identity);
  const moved = suite ? moveWorkflows(target, name) : [];
  report(target, moved);
}

/** One repository has one .github folder, so each service gets its own files. */
function moveWorkflows(target, name) {
  const root = path.resolve(target, "../..");
  const own = path.join(target, ".github");
  const moved = [];
  for (const file of fs.readdirSync(path.join(own, "workflows"))) {
    const text = fs.readFileSync(path.join(own, "workflows", file), "utf8");
    const destination = `.github/workflows/${name}-${file}`;
    write(root, destination, forSuite(text, name));
    moved.push(path.join(root, destination));
  }
  fs.rmSync(own, { recursive: true });
  return moved;
}

function forSuite(text, name) {
  const folder = `services/${name}`;
  const paths = `    paths: ["${folder}/**", ".github/workflows/${name}-*"]\n`;
  return text
    .replace(/^name: (.+)$/m, `name: ${name}-$1`)
    .replace('tags: ["v*"]', `tags: ["${name}/v*"]`)
    .replace("    branches: [main]\n", `    branches: [main]\n${paths}`)
    .replace("  pull_request:\n", `  pull_request:\n${paths}`)
    .replace(/^( +IMAGE: .+)$/m, `$1/${name}`)
    .replaceAll(/ \.\/(\S+) # suite$/gm, ` ${folder}/$1`)
    .replaceAll(/ \. # suite$/gm, ` ${folder}`);
}

function copyReference(source, target) {
  const root = path.join(handbook, "reference", source);
  const tracked = execFileSync("git", ["ls-files", "-z"], { cwd: root });
  for (const file of tracked.toString().split("\0").filter(Boolean)) {
    if (!FROM_TEMPLATES.has(file)) {
      write(target, file, fs.readFileSync(path.join(root, file)));
    }
  }
}

function copyTemplates({ source, uses }, target, name) {
  for (const [template, destination] of templateIndex()) {
    const wanted = uses.some((use) => destination.startsWith(use));
    const tool = !source && TOOL_FILES.test(destination);
    if ((!wanted && !tool) || destination.includes("NNNN")) continue;
    // The reference is the tested version of a file that both have.
    if (fs.existsSync(path.join(target, destination))) continue;
    const text = fs.readFileSync(
      path.join(import.meta.dirname, template),
      "utf8",
    );
    write(target, destination, fill(text, name));
  }
}

/** Reads the destinations from the index, so the list has one home. */
function templateIndex() {
  const index = fs.readFileSync(
    path.join(import.meta.dirname, "README.md"),
    "utf8",
  );
  return [...index.matchAll(/^\| \[[^\]]+\]\(([^)]+)\) \| `([^`]+)`/gm)].map(
    ([, template, destination]) => [template, destination],
  );
}

function fill(text, name) {
  return text
    .replaceAll("<APP_NAME>", name)
    .replaceAll("<PACKAGE_NAME>", name)
    .replaceAll("<PROJECT_NAME>", name)
    .replaceAll("<RESOURCE>", "widgets");
}

function writePackage(target) {
  const manifest = readJson(target, "package.json");
  for (const script of [
    "start",
    "migrate",
    "migrate:create",
    "test:integration",
  ]) {
    delete manifest.scripts[script];
  }
  const tools = Object.keys(manifest.devDependencies).filter(
    (dependency) => !/testcontainers|@types\/pg/.test(dependency),
  );
  manifest.devDependencies = Object.fromEntries(
    tools.map((tool) => [tool, manifest.devDependencies[tool]]),
  );
  manifest.dependencies = {};
  // The release publishes it. npm refuses a private package at the last step.
  delete manifest.private;
  delete manifest.allowScripts;
  manifest.exports = {
    ".": { types: "./dist/index.d.ts", default: "./dist/index.js" },
  };
  manifest.files = ["dist"];
  writeJson(target, "package.json", manifest);
  write(
    target,
    "src/index.ts",
    "export function greet(name: string): string {\n  return `Hello, ${name}.`;\n}\n",
  );
  write(
    target,
    "src/index.test.ts",
    'import { expect, it } from "vitest";\nimport { greet } from "./index.js";\n\nit("greets by name", () => {\n  expect(greet("Ada")).toBe("Hello, Ada.");\n});\n',
  );
  write(
    target,
    "src/release.test.ts",
    `import { execFileSync } from "node:child_process";
import { expect, it } from "vitest";
import manifest from "../package.json" with { type: "json" };

it("can be released with the tag of its version", () => {
  const tag = \`v\${manifest.version}\`;
  const args = ["release-version.mjs", tag, "--publish"];
  const version = execFileSync(process.execPath, args, { encoding: "utf8" });

  expect(version.trim()).toBe(manifest.version);
});
`,
  );
}

function rename(target, name) {
  for (const file of ["package.json", "package-lock.json"]) {
    if (!fs.existsSync(path.join(target, file))) continue;
    const manifest = readJson(target, file);
    manifest.name = name;
    if (manifest.packages) manifest.packages[""].name = name;
    writeJson(target, file, manifest);
  }
  replaceIn(target, "Dockerfile", /source="[^"]+"/, 'source="<SOURCE_URL>"');
}

/** The compose file, the example settings and the defaults use one name. */
function renameIdentity(target, name, places) {
  for (const [file, pattern] of places) {
    if (!fs.existsSync(path.join(target, file))) {
      throw new Error(`the reference has no ${file}`);
    }
    replaceIn(target, file, pattern, `$1${name}`);
  }
}

function replaceIn(target, name, pattern, replacement) {
  const file = path.join(target, name);
  if (!fs.existsSync(file)) return;
  const text = fs.readFileSync(file, "utf8");
  if (!pattern.test(text)) throw new Error(`${name} has no ${pattern}`);
  fs.writeFileSync(file, text.replace(pattern, replacement));
}

function report(target, moved) {
  const open = fs
    .readdirSync(target, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(entry.parentPath, entry.name))
    .concat(moved)
    .filter((file) => /<[A-Z][A-Z0-9_]+>/.test(fs.readFileSync(file, "utf8")))
    .map((file) => path.relative(target, file));
  console.log(`Created ${target}`);
  console.log(`Replace the placeholders in:\n  ${open.sort().join("\n  ")}`);
}

function write(target, file, content) {
  const destination = path.join(target, file);
  fs.mkdirSync(path.dirname(destination), { recursive: true });
  fs.writeFileSync(destination, content);
}

function readJson(target, file) {
  return JSON.parse(fs.readFileSync(path.join(target, file), "utf8"));
}

function writeJson(target, file, value) {
  write(target, file, `${JSON.stringify(value, null, 2)}\n`);
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}
