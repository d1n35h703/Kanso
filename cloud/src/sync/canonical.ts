/**
 * Deterministic JSON Canonicalization and SHA-256 Hashing.
 * Matches RFC 8785 (JSON Canonicalization Scheme / JCS) principles:
 * - Object keys are sorted lexicographically by UTF-16 code units.
 * - Whitespace is completely omitted outside string literals.
 * - Numbers and booleans format without trailing zeroes or exponent quirks.
 * - Array element order is strictly preserved.
 */

export function toCanonicalJson(val: unknown): string {
  if (val === null || val === undefined) {
    return "null";
  }
  if (typeof val === "boolean" || typeof val === "number") {
    return JSON.stringify(val);
  }
  if (typeof val === "string") {
    return JSON.stringify(val);
  }
  if (Array.isArray(val)) {
    return "[" + val.map(toCanonicalJson).join(",") + "]";
  }
  if (typeof val === "object") {
    const obj = val as Record<string, unknown>;
    const keys = Object.keys(obj)
      .filter((k) => obj[k] !== undefined)
      .sort();
    const parts = keys.map(
      (k) => JSON.stringify(k) + ":" + toCanonicalJson(obj[k])
    );
    return "{" + parts.join(",") + "}";
  }
  return JSON.stringify(val);
}

export async function computeSha256(str: string): Promise<string> {
  const data = new TextEncoder().encode(str);
  const hashBuffer = await crypto.subtle.digest("SHA-256", data);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map((b) => b.toString(16).padStart(2, "0")).join("");
}
