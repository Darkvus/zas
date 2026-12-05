import type { Result } from "./api";

export interface Group {
  kind: Result["kind"];
  results: Result[];
}

/**
 * Results under one heading per kind, in the order the kinds first appear. The
 * results of a kind keep their own order. Selecting with the arrows follows the
 * same order, which is what `flatten` gives.
 */
export function groupResults(results: Result[]): Group[] {
  const groups: Group[] = [];
  for (const result of results) {
    const group = groups.find((candidate) => candidate.kind === result.kind);
    if (group) group.results.push(result);
    else groups.push({ kind: result.kind, results: [result] });
  }
  return groups;
}

export function flatten(groups: Group[]): Result[] {
  return groups.flatMap((group) => group.results);
}
