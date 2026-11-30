// The Bun scripts that write Rust, and the Rust files they write.
// check:line-width leaves both alone, and check:literals leaves the scripts alone,
// until rule-table-codegen moves each writer to Rust (CODING_STANDARDS 3.10).

/** The text of a comment line, without its marker, or the line when it is code. */
export function commentText(line: string): string {
  return line.trim().replace(/^(\/\/[/!]?|#|\*)\s?/, "");
}

/** The Bun script named as writer by a generated Rust file's do-not-edit header. */
export function writerOf(text: string): string | undefined {
  const header = text.split("\n").slice(0, 12).map(commentText).join(" ");
  if (!/do not edit|regenerate with/i.test(header)) return undefined;
  return /oracle\/[\w/-]+\.ts/.exec(header)?.[0];
}

/**
 * Returns the files to leave alone from `texts` (a map of tracked paths to
 * file contents).
 * Includes each Bun script named in a generated file's header or calling
 * `writeRust`, plus each Rust file such a script writes.
 */
export function rustWriterFiles(texts: Map<string, string>): Set<string> {
  const found = new Set<string>();
  for (const [file, text] of texts) {
    const writer = file.endsWith(".rs") ? writerOf(text) : undefined;
    if (writer !== undefined) found.add(writer).add(file);
    if (file.endsWith(".ts") && /\bwriteRust\(/.test(text)) found.add(file);
  }
  return found;
}
