export interface DiffLine {
  kind: "same" | "added" | "removed";
  text: string;
  /** Line numbers in the old and the new text; null on the side the line is missing from. */
  oldNumber: number | null;
  newNumber: number | null;
}

/** Above this many cells the table gets too big; the diff then shows a full replacement. */
const MAX_TABLE_CELLS = 4_000_000;

/** A line diff from the longest common subsequence: templates are a few hundred lines at most. */
export function lineDiff(oldText: string, newText: string): DiffLine[] {
  const oldLines = oldText.split("\n");
  const newLines = newText.split("\n");
  if (oldLines.length * newLines.length > MAX_TABLE_CELLS) {
    return [
      ...oldLines.map((text, index) => ({ kind: "removed" as const, text, oldNumber: index + 1, newNumber: null })),
      ...newLines.map((text, index) => ({ kind: "added" as const, text, oldNumber: null, newNumber: index + 1 })),
    ];
  }
  // common[i][j] = length of the longest common subsequence of oldLines[i..] and newLines[j..]
  const common = Array.from({ length: oldLines.length + 1 }, () => new Uint32Array(newLines.length + 1));
  for (let i = oldLines.length - 1; i >= 0; i--) {
    for (let j = newLines.length - 1; j >= 0; j--) {
      common[i][j] = oldLines[i] === newLines[j] ? common[i + 1][j + 1] + 1 : Math.max(common[i + 1][j], common[i][j + 1]);
    }
  }
  const lines: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < oldLines.length || j < newLines.length) {
    if (i < oldLines.length && j < newLines.length && oldLines[i] === newLines[j]) {
      lines.push({ kind: "same", text: oldLines[i], oldNumber: i + 1, newNumber: j + 1 });
      i++;
      j++;
    } else if (i < oldLines.length && (j === newLines.length || common[i + 1][j] >= common[i][j + 1])) {
      // Removed lines come before the added lines that replace them, as in unified diffs.
      lines.push({ kind: "removed", text: oldLines[i], oldNumber: i + 1, newNumber: null });
      i++;
    } else {
      lines.push({ kind: "added", text: newLines[j], oldNumber: null, newNumber: j + 1 });
      j++;
    }
  }
  return lines;
}
