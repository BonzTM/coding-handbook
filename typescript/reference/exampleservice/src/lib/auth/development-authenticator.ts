import type { Principal } from "../../core/auth.js";
import type { Authenticator } from "./token-authenticator.js";

const principal: Principal = {
  subject: "local-developer",
  tenantId: "local",
  roles: new Set(["widgets.reader", "widgets.writer"]),
};

/** Accepts every caller. Configuration permits it only in development and test. */
export class DevelopmentAuthenticator implements Authenticator {
  isReady(): boolean {
    return true;
  }

  authenticate(): Promise<Principal> {
    return Promise.resolve(principal);
  }
}
