# HTTP project picker
Created for the startup project-selection experience in HTTP Desk.

## Specs
1. S1: "el app debe iniciar con una interface para seleccionar un proyecto, el app se va a enforcar en usar archivos .http"
2. S2: Selecting a project directory lists `.http` request files found in that project, as the minimal usable interpretation of the requested `.http` focus.

## Tasks
- T1 — S1-S2 — Implement startup directory selection and recursive `.http` discovery/listing — commit: not created (user did not request a commit)

## Log
- L1: el app debe iniciar con una interface para seleccionar un proyecto, el app se va a enforcar en usar archivos .http
- L2: Added a native project-folder picker, recursive sorted `.http` listing, picker cancellation/error feedback, and README instructions. Verified with `cargo fmt --check`, `cargo test` (1 passed), `cargo check`, `just --list`, and `git diff --check`.
