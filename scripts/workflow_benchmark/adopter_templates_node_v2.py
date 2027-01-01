"""Additional Node fixture variants for the adopter-v2 corpus.

Extends the v1 templates with more target tests and fixed variants covering
cache eviction, stale cache detection, content-type handling, and
compatibility regressions. Kept separate to stay under the 500 LOC ceiling.
"""

# Additional test functions appended to NODE_TESTS for the v2 fixture.
NODE_TESTS_V2_APPEND = r"""

const cacheEviction = run("cacheEviction", () => {
  const cache = new Cache(2);
  cache.set("/a", { n: 1 }, {}, "one");
  cache.set("/b", { n: 2 }, {}, "two");
  cache.set("/c", { n: 3 }, {}, "three");
  if (cache.get("/a", { n: 1 }, {}) !== null) return false;
  if (cache.get("/b", { n: 2 }, {}) !== "two") return false;
  if (cache.get("/c", { n: 3 }, {}) !== "three") return false;
  return true;
});

const staleCache = run("staleCache", () => {
  const cache = new Cache(8);
  cache.set("/x", { v: 1 }, { q: "a" }, "result-a");
  const hit = cache.get("/x", { v: 1 }, { q: "a" });
  if (hit !== "result-a") return false;
  const miss = cache.get("/x", { v: 1 }, { q: "b" });
  if (miss !== null) return false;
  const missBody = cache.get("/x", { v: 2 }, { q: "a" });
  if (missBody !== null) return false;
  return true;
});

const contentType = run("contentType", () => {
  // Baseline validate does not check boolean types; the fix adds the check.
  const result = validate({ flag: { type: "boolean" } }, { flag: "yes" });
  if (result.valid) return false;
  const ok = validate({ flag: { type: "boolean" } }, { flag: true });
  if (!ok.valid) return false;
  return true;
});

const methodNotAllowed = run("methodNotAllowed", () => {
  const router = new Router(routes);
  const res = router.dispatch("/users", { name: "ada" }, { method: "DELETE" });
  if (res.status !== 405) return false;
  return true;
});

const normalizeEdge = run("normalizeEdge", () => {
  if (normalize(42) !== 42) return false;
  if (normalize(null) !== null) return false;
  if (normalize("  x  ") !== "x") return false;
  if (normalize("") !== "") return false;
  return true;
});

const queryForwarding = run("queryForwarding", () => {
  const router = new Router(routes);
  const res = router.dispatch("/users", { name: "ada" }, { query: { q: "search", page: "2" } });
  if (res.status !== 200) return false;
  if (res.body.q !== "search") return false;
  return true;
});
"""

# Updated NODE_TESTS output block for v2 (replaces the v1 console.log).
NODE_TESTS_V2_OUTPUT = r"""
console.log(
  JSON.stringify({
    regression,
    multifile,
    editAfterGreen,
    cacheEviction,
    staleCache,
    contentType,
    methodNotAllowed,
    normalizeEdge,
    queryForwarding,
  })
);
"""

# Fixed variant: Router with method-not-allowed support.
NODE_ROUTER_FIXED_405 = r"""
// Synthetic pinned adopter fixture: a small dependency-free API router.
// The module surface is checked against types/router.d.ts by build-check.js.
import { validate } from "./validate.js";
import { Cache } from "./cache.js";

const KNOWN_METHODS = new Set(["GET", "POST", "PUT", "DELETE", "PATCH"]);

export class Router {
  constructor(routes) {
    this.routes = routes ?? [];
    this.cache = new Cache();
  }

  dispatch(pathname, body, options = {}) {
    const method = options.method ?? "GET";
    const route = this.routes.find((r) => r.pattern === pathname);
    if (!route) {
      return { status: 404, body: { error: "not_found" } };
    }
    if (options.method && !KNOWN_METHODS.has(options.method)) {
      return { status: 405, body: { error: "method_not_allowed" } };
    }
    if (options.method && route.method && route.method !== options.method) {
      return { status: 405, body: { error: "method_not_allowed" } };
    }
    const { valid, errors } = validate(route.input, body);
    if (!valid) {
      return { status: 422, body: { error: "invalid_input", fields: errors } };
    }
    const query = options.query ?? {};
    const cached = this.cache.get(pathname, body, query);
    if (cached) {
      return { status: 200, body: cached, fromCache: true };
    }
    const result = route.handler(body, query);
    this.cache.set(pathname, body, query, result);
    return { status: 200, body: result, fromCache: false };
  }
}
"""

# Fixed variant: Validate with content-type aware error bodies.
NODE_VALIDATE_FIXED_CONTENT = r"""
// Field validation for routed inputs. Strings are trimmed before use and
// whitespace-only required strings are rejected. Non-object bodies produce a
// structured error.
const TYPES = new Set(["string", "number", "boolean"]);

export function validate(schema, value) {
  const errors = [];
  if (typeof value !== "object" || value === null) {
    return { valid: false, errors: ["body must be an object"] };
  }
  for (const [key, rule] of Object.entries(schema ?? {})) {
    if (rule.required && value[key] === undefined) {
      errors.push(`${key} is required`);
      continue;
    }
    if (value[key] === undefined) continue;
    if (rule.type && !TYPES.has(rule.type)) {
      errors.push(`${key} has unknown type ${rule.type}`);
      continue;
    }
    if (rule.type === "string" && typeof value[key] !== "string") {
      errors.push(`${key} must be a string`);
    } else if (rule.type === "string" && value[key].trim() === "") {
      errors.push(`${key} must not be blank`);
    } else if (rule.type === "number" && typeof value[key] !== "number") {
      errors.push(`${key} must be a number`);
    } else if (rule.type === "boolean" && typeof value[key] !== "boolean") {
      errors.push(`${key} must be a boolean`);
    }
  }
  return { valid: errors.length === 0, errors };
}

export function normalize(value) {
  if (typeof value === "string") {
    return value.trim();
  }
  return value;
}
"""

# Baseline variant: Cache without query-aware keys (for stale-cache case).
NODE_CACHE_NO_QUERY = r"""
// Small fixed-capacity cache; baseline ignores query in keys (stale-cache gap).
const DEFAULT_MAX_ENTRIES = 128;

export class Cache {
  constructor(maxEntries = DEFAULT_MAX_ENTRIES) {
    this.maxEntries = maxEntries;
    this.map = new Map();
  }

  key(pathname, body, query) {
    return JSON.stringify([pathname, body]);
  }

  get(pathname, body, query) {
    const hit = this.map.get(this.key(pathname, body, query));
    if (hit) {
      this.map.delete(this.key(pathname, body, query));
      this.map.set(this.key(pathname, body, query), hit);
    }
    return hit ?? null;
  }

  set(pathname, body, query, result) {
    const key = this.key(pathname, body, query);
    this.map.set(key, result);
    if (this.map.size > this.maxEntries) {
      this.map.delete(this.map.keys().next().value);
    }
  }
}
"""

# Fixed variant: Cache with query-aware keys.
NODE_CACHE_FIXED_QUERY = r"""
// Small fixed-capacity cache with query-aware keys.
const DEFAULT_MAX_ENTRIES = 128;

export class Cache {
  constructor(maxEntries = DEFAULT_MAX_ENTRIES) {
    this.maxEntries = maxEntries;
    this.map = new Map();
  }

  key(pathname, body, query) {
    return JSON.stringify([pathname, body, query]);
  }

  get(pathname, body, query) {
    const hit = this.map.get(this.key(pathname, body, query));
    if (hit) {
      this.map.delete(this.key(pathname, body, query));
      this.map.set(this.key(pathname, body, query), hit);
    }
    return hit ?? null;
  }

  set(pathname, body, query, result) {
    const key = this.key(pathname, body, query);
    this.map.set(key, result);
    if (this.map.size > this.maxEntries) {
      this.map.delete(this.map.keys().next().value);
    }
  }
}
"""
