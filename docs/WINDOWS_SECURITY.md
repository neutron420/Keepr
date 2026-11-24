# DevVault Windows Platform Security Architecture

## 1. NTFS Access Control Lists (ACLs)
When DevVault creates its application data folder or vault file:
- Inherited permissions are stripped.
- Explicit ACEs are attached:
  - `Current User SID`: `GENERIC_ALL` (`Full Control`).
  - `NT AUTHORITY\SYSTEM`: `GENERIC_ALL`.
  - All other SIDs (including `Users`, `Guests`, `CREATOR OWNER`) are denied.

## 2. Windows Memory Protection
- Sensitive buffers use Windows `VirtualLock` to deter paging memory to swap.
- On shutdown or drop, `SecureZeroMemory` is called to prevent compiler optimization dead-code stripping.

## 3. Window Display Capture Exclusion
- Windows desktop windows call `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` to prevent background screen scrapers from capturing plaintext secrets when displayed.
