// Prints the version of a release tag: v1.2.3, or orders/v1.2.3 in a suite.
// Usage: node release-version.mjs <tag> [--publish]
import { readFileSync } from "node:fs";

const [tag = "", mode] = process.argv.slice(2);
const manifest = JSON.parse(readFileSync("package.json", "utf8"));
const version =
  /^(?:[a-z][a-z0-9-]*\/)?v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(tag)?.[1];

if (version !== manifest.version) {
  console.error(`tag ${tag} does not match version ${manifest.version}`);
  process.exitCode = 1;
} else if (mode === "--publish" && manifest.private) {
  // npm refuses a private package only at the last step. A dry run passes.
  console.error('delete "private" from package.json before the first release');
  process.exitCode = 1;
} else {
  console.log(version);
}
