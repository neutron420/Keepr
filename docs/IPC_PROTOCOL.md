# DevVault Local IPC Protocol Specification

## 1. Transport Layer
- **Windows**: Local Named Pipe `\\.\pipe\devvault-<current-user-sid>`.
- Security Descriptor: Restricts read/write access strictly to the owner user SID.

## 2. Framing & Serialization
- Length-prefixed binary frames: 4-byte big-endian payload length followed by CBOR/JSON payload.
- Maximum frame size: 64 KiB (prevents memory allocation flooding).

## 3. Handshake & Message Types
1. `ClientHello`: Client process ID, client version, request nonce.
2. `ServerHello`: Protocol version, session status (Locked / Unlocked).
3. `SecretRequest`: Target project, executable path, arguments list, working directory, cryptographic request digest ($\text{SHA256}(\text{Executable} \mathbin{\Vert} \text{Args} \mathbin{\Vert} \text{Cwd})$).
4. `ApprovalPending`: Server emits prompt to Desktop UI.
5. `SecretResponse`: Authenticated list of key-value environment variables or error code (`Unauthorized`, `Denied`, `SessionLocked`).
