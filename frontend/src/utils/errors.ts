/** A human-readable message for any thrown value. */
export function errorMessage(err: unknown): string {
  if (err instanceof Error && err.message) return err.message
  if (typeof err === 'string' && err) return err
  if (err !== null && typeof err === 'object') {
    try {
      return `unexpected error: ${JSON.stringify(err)}`
    } catch {
      // Circular or otherwise unserializable: fall through to String().
    }
  }
  return `unexpected error: ${String(err)}`
}
