---
"checksync": patch
---

Autofix (`--update-tags`) now keeps each line's own line ending, rather than rewriting the whole file with `\n`. Lines it doesn't change are written back byte for byte, and a file without a final line break still has none unless its last line is deleted (#665).
