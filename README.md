# HTTP Desk

A desktop REST client starter built with Rust and GPUI.

## Requirements

- Rust toolchain (edition 2024)
- Platform dependencies required by [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)

## Run

```sh
just dev
```

At startup, choose a project directory to list its `.http` request files recursively. The request editor and HTTP execution are not implemented yet.
