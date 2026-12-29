/**
 * An error whose text this service wrote. The text names no value, so a log may
 * contain it. Every other error can quote data, for example the value that
 * PostgreSQL refused.
 */
export class ServiceError extends Error {
  override readonly name: string = "ServiceError";
}
