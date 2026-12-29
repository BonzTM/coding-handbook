import { forbidden, unauthenticated } from "./errors.js";

export type Role = "widgets.reader" | "widgets.writer";

export type Principal = Readonly<{
  subject: string;
  tenantId: string;
  roles: ReadonlySet<string>;
}>;

export function requireRole(
  principal: Principal | undefined,
  role: Role,
): Principal {
  if (principal === undefined) throw unauthenticated();
  if (!principal.roles.has(role)) throw forbidden();
  return principal;
}
