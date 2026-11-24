# DevVault CLI Specification

## 1. Command Taxonomy

```text
vault <COMMAND>

Commands:
  setup     Initialize a new encrypted vault container
  unlock    Authenticate and unlock the local session
  lock      Invalidate active session and zeroize DEK
  status    Show vault health, lock status, and generation
  projects  List, create, or delete projects
  list      List environment variables for a project (names only)
  get       Retrieve a single variable value
  set       Set or update a variable in a project
  delete    Remove a variable from a project
  import    Import a .env file into a project
  export    Export project variables to stdout or a file
  backup    Create an authenticated encrypted backup file
  verify    Verify the cryptographic integrity of a vault file
  run       Spawn a child command with injected environment variables
```

## 2. Child Process Execution (`vault run`)
```bash
vault run <project> [--env <environment>] -- <command> [args...]
```
- Direct execution without shell wrappers.
- Injects project secrets into child process environment block.
