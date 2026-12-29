import type { FieldError } from "./schemas.js";

export type ValidationIssue = Readonly<{
  keyword: string;
  instancePath: string;
  message?: string | undefined;
  params: Readonly<Record<string, unknown>>;
}>;

/** Translates Zod issues to the shared field codes. */
export function toFieldErrors(
  issues: readonly ValidationIssue[],
): readonly FieldError[] {
  return issues.flatMap((issue) => {
    const field = issue.instancePath.split("/").filter(Boolean).join(".");
    if (issue.keyword === "unrecognized_keys") {
      return unknownFields(field, issue.params.keys);
    }
    const message = issue.message ?? "The value is not valid.";
    return [{ field, code: codeFor(issue), message }];
  });
}

function unknownFields(parent: string, keys: unknown): FieldError[] {
  const names = Array.isArray(keys) ? keys.map(String) : [];
  return names.map((name) => ({
    field: parent === "" ? name : `${parent}.${name}`,
    code: "unknown_field",
    message: "The field is not part of this request.",
  }));
}

function codeFor({ keyword, message, params }: ValidationIssue): string {
  const sized = params.origin === "string" || params.origin === "array";
  switch (keyword) {
    case "invalid_type":
      return message?.endsWith("received undefined") === true
        ? "required"
        : "invalid_type";
    case "too_small":
      return sized ? "too_short" : "out_of_range";
    case "too_big":
      return sized ? "too_long" : "out_of_range";
    case "invalid_format":
      return "invalid_format";
    default:
      return "not_allowed";
  }
}
