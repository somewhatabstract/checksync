---
"checksync": patch
---

Configuration files now accept any relative path or glob in `includeGlobs`, `excludeGlobs` and `ignoreFiles`, such as `**/*.js`, `x/**` or `src/`. Before, wildcards inside a name, one-letter names and trailing slashes failed validation. Only paths that start with `/`, and empty strings, are refused now.
