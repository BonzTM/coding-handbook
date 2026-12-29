# Module Design

Which module may import which, and what a module exposes.

## Default Approach

Organize by capability, point dependencies inward, and expose the smallest stable surface.

### Dependency Direction

`api -> core <- db`. Core owns the domain types, the use cases and the ports.

```ts
// src/api/widgets-route.ts
import { createWidget } from "../core/widgets.js";

// src/db/postgres-widget-repository.ts
import type { WidgetRepository } from "../core/widgets.js";
```

- Core never imports `../api`, `../db`, Fastify, React, Pino, `pg` or a generated transport model, and never reads the environment.
- Transport and persistence modules translate between framework values and core values. No adapter type appears in a domain signature.
- `src/index.ts` is the composition root. Only it imports every concrete side.
- A feature never imports the private files of another feature. Move code to a shared module only after a second consumer exists. See [shared-constructs.md](shared-constructs.md).

### Imports And Exports

- Use named exports, direct imports, `import type` for types, and the `.js` extension.
- Keep a barrel file shallow. Never re-export a whole subtree.
- An alias must resolve in the emitted code and in a packed consumer, not only in the editor.

### Boundaries And Initialization

- A module owns its invariants, its constructors and its error codes. Consumers receive values or narrow ports, not mutable internals.
- Pass dependencies through a constructor or a function. Use no service locator, ambient configuration or mutable singleton.
- An import has no side effect. It opens no connection, reads no secret, starts no timer and registers no process handler.
- An import cycle is an error, even when it starts today. Move the shared contract inward, invert the dependency with a port, or merge the modules.

### Boundary Enforcement

Copy [eslint.config.mjs](../templates/eslint.config.mjs) and [check-imports.mjs](../templates/check-imports.mjs) together. `npm run lint` runs both.

- ESLint blocks framework imports and `process` in core.
- The graph check uses the TypeScript resolver of the project. It follows static imports, re-exports, type imports and literal dynamic imports in `src/`. Keep import paths in core literal, because it cannot follow a computed path.
- Production code cannot import a test file or helper. Tests may.
- When you change these rules, test a nested adapter import, a two-file cycle and a valid inward import.
- Keep the type check on. It finds an unresolved module.

### Public Libraries

- List every entry point in `exports`. Internal files stay unavailable.
- Exported types, values, subpaths and errors are a contract. See [contracts-and-compatibility.md](contracts-and-compatibility.md).
- Produce the declarations and the JavaScript in one build. Install the packed package in a consumer and import every entry point.
- A consumer must not depend on fixture builders, test globals or source aliases.

## Common Mistakes And Forbidden Patterns

- A `utils.ts` or `common.ts` that has no owner.
- Structural typing that skips a mapping between two layers.
- A test-only hook in a production export.

## Verification And Proof

- `npm run lint` reports no cycle and no forbidden direction.
- Core tests run without network, database, environment or framework.
- Adapter tests prove the mapping in both directions.
- Each new module has one owner and one responsibility.

Related: [project setup](project-setup.md).
