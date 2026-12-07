/** A normalized command error: a real `Error` (so `.message` keeps working in
 *  existing `catch` sites) that also carries the structured `kind`/`code`. */
class IpcError extends Error {
  kind: string;
  code: string | null;
  position: number | null;

  constructor(kind: string, message: string, code: string | null, position: number | null) {
    super(message);
    this.name = "IpcError";
    this.kind = kind;
    this.code = code;
    this.position = position;
  }
}

function isSerializedAppError(value: unknown): value is {
  kind: string;
  message: string;
  code: string | null;
  position: number | null;
} {
  return (
    typeof value === "object" &&
    value !== null &&
    "kind" in value &&
    "message" in value &&
    typeof (value as { kind: unknown }).kind === "string"
  );
}

/** Convert a rejected command value into an `IpcError`. */
export function normalizeError(raw: unknown): Error {
  if (isSerializedAppError(raw)) {
    return new IpcError(raw.kind, raw.message, raw.code ?? null, raw.position ?? null);
  }
  if (raw instanceof Error) return raw;
  return new Error(typeof raw === "string" ? raw : String(raw));
}

export async function normalizeCommandError<T>(promise: Promise<T>): Promise<T> {
  try {
    return await promise;
  } catch (raw) {
    throw normalizeError(raw);
  }
}

/** True when the error is `AppError::SessionNotFound`. */
export function isSessionNotFound(err: unknown): boolean {
  return err instanceof IpcError && err.kind === "SessionNotFound";
}


