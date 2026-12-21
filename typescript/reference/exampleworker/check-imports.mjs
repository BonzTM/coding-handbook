import path from "node:path";
import ts from "typescript";

const root = process.cwd();
const config = ts.getParsedCommandLineOfConfigFile(
  "tsconfig.json",
  {},
  {
    ...ts.sys,
    onUnRecoverableConfigFileDiagnostic: failConfig,
  },
);
if (!config) throw new Error("No TypeScript project");
config.errors.forEach(failConfig);

function failConfig(diagnostic) {
  throw new Error(
    ts.flattenDiagnosticMessageText(diagnostic.messageText, "\n"),
  );
}

function local(file) {
  return path.relative(root, file).split(path.sep).join("/");
}

function moduleName(node, core) {
  if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) {
    return node.moduleSpecifier?.text;
  }
  if (ts.isImportTypeNode(node) && ts.isLiteralTypeNode(node.argument)) {
    return node.argument.literal.text;
  }
  if (!ts.isCallExpression(node)) return;
  if (
    node.expression.kind !== ts.SyntaxKind.ImportKeyword &&
    !(ts.isIdentifier(node.expression) && node.expression.text === "require")
  )
    return;
  const arg = node.arguments[0];
  if (arg && ts.isStringLiteralLike(arg)) return arg.text;
  if (core) throw new Error("core requires literal module paths");
}

function testCode(file) {
  return (
    /^src\/(test|testutil)\//.test(file) || /\.(test|spec)\.tsx?$/.test(file)
  );
}

function checkEdge(file, specifier, target) {
  if (testCode(file)) return;
  if (testCode(target)) {
    throw new Error(file + " imports test code " + target);
  }
  if (!file.startsWith("src/core/")) return;
  const adapter = /^(fastify|react|react-dom|pg|pino|(?:node:)?process)(\/|$)/;
  if (
    adapter.test(specifier) ||
    (target.startsWith("src/") && !target.startsWith("src/core/"))
  ) {
    throw new Error(file + " imports adapter " + specifier);
  }
}

function dependencies(source, options) {
  const file = local(source.fileName);
  const core = file.startsWith("src/core/");
  const edges = new Set();
  const nodes = [source];
  for (let i = 0; i < nodes.length; i++) {
    const node = nodes[i];
    ts.forEachChild(node, (child) => {
      nodes.push(child);
    });
    const name = moduleName(node, core);
    if (name === undefined) continue;
    const resolved = ts.resolveModuleName(
      name,
      source.fileName,
      options,
      ts.sys,
    ).resolvedModule;
    const target = resolved ? local(resolved.resolvedFileName) : "";
    if (!target && name.startsWith(".") && /\.[cm]?[jt]sx?$/.test(name)) {
      throw new Error(file + " cannot resolve " + name);
    }
    checkEdge(file, name, target);
    if (target.startsWith("src/")) edges.add(target);
  }
  return edges;
}

function checkCycles(graph) {
  const done = new Set();
  for (const start of graph.keys()) {
    const active = new Map();
    const stack = [start];
    while (stack.length) {
      const file = stack.at(-1);
      if (done.has(file)) {
        stack.pop();
        continue;
      }
      if (!active.has(file)) active.set(file, graph.get(file).values());
      const next = active.get(file).next();
      if (next.done) {
        active.delete(file);
        done.add(stack.pop());
      } else if (active.has(next.value)) {
        throw new Error("Import cycle " + [...stack, next.value].join(" -> "));
      } else if (graph.has(next.value)) {
        stack.push(next.value);
      }
    }
  }
}

const graph = new Map();
const program = ts.createProgram(config.fileNames, config.options);
for (const file of program.getSourceFiles()) {
  if (local(file.fileName).startsWith("src/") && !file.isDeclarationFile) {
    graph.set(local(file.fileName), dependencies(file, config.options));
  }
}
if (!graph.size) throw new Error("No source modules in src/");
checkCycles(graph);
