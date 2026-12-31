// Lexical boundary for trusted configuration and disposable fixture trees.
// Hosts must still provide private directories free of untrusted symlinks.
import { isAbsolute, relative, sep } from "node:path";

export function inside(base, path) {
  const part = relative(base, path);
  return part !== "" && part !== ".." && !part.startsWith(".." + sep) && !isAbsolute(part);
}

export function scoped(base, operation, pathCount = 1) {
  return function checked(...args) {
    for (const path of args.slice(0, pathCount)) {
      if (!isAbsolute(path) || !inside(base, path)) throw new RangeError("Path outside workspace");
    }
    return operation(...args);
  };
}
