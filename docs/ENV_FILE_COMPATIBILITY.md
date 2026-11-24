# DevVault .env File Compatibility & Grammar Specification

## 1. Supported Grammar Rules

1. **Assignments**: `KEY=value`, `KEY = value`, `export KEY=value`.
2. **Quoting**:
   - Single quotes (`'value'`): Treated as raw string; escape characters are not evaluated.
   - Double quotes (`"value"`): Interprets `\n`, `\r`, `\t`, `\\`, and `\"`.
   - Unquoted values: Trailing comments stripped unless escaped.
3. **Multiline Strings**: Double-quoted strings spanning multiple lines preserve embedded line breaks.
4. **Comments & Whitespace**: Lines starting with `#` are comments. Blank lines are skipped.
5. **Character Encodings**: Full UTF-8 support; CRLF and LF line endings normalized.

## 2. Security Restrictions
- Shell variable substitution (e.g., `$FOO`, `${BAR:-default}`) is intentionally NOT executed. DevVault parses environment variables statically to prevent arbitrary code execution during import.
