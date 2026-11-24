# DevVault Secure Coding Guidelines

## 1. Mandatory Invariants for Engineers

1. **Explicit Error Types**: Never use `unwrap()` or `expect()` in production code paths. Use `Result<T, VaultError>`.
2. **Secret Masking**: Any type storing sensitive credentials must implement `Zeroize` and format `Debug` as `"[REDACTED]"`.
3. **Bounded Allocations**: All binary deserialization routines must enforce upper bounds before allocating vectors.
4. **No Shell Invocations**: Never construct string commands passed to `cmd.exe` or `powershell.exe`. Use direct `std::process::Command` with argument slices.
