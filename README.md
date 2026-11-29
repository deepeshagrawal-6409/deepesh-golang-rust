# Rust + Go Hybrid Application

A small hybrid application where a **Rust (Axum)** service concurrently fetches external API data and persists it to a shared JSON file, and a **Go (`net/http`)** service reads and serves that JSON file over HTTP.

## Project Structure

```text
hybrid-assignment/
├── rust-fetch/          # Rust Axum HTTP server on :8082 (GET /fetch)
├── go-serve/            # Go net/http server on :8080 (GET /serve)
└── data/
    └── posts.json       # Generated at runtime by rust-fetch
```

## Prerequisites

- **Rust** (stable toolchain with `cargo`)
- **Go** (1.21+)

## Setup & Run

Open two terminals in the `hybrid-assignment/` directory:

### 1. Start the Rust Fetch Service (`:8082`)

```bash
cd rust-fetch
cargo run
```

### 2. Start the Go Serve Service (`:8080`)

```bash
cd go-serve
go run .
```

> Both services automatically resolve `data/posts.json` whether you run them from `hybrid-assignment/` or from inside `rust-fetch/` / `go-serve/`. You can also override the path using the `DATA_FILE` environment variable.

## Usage & Verification

1. **Test missing-file error handling (before fetching):**
   ```bash
   curl -i http://localhost:8080/serve
   ```
   Returns `404 Not Found`:
   ```json
   {
     "error": "Data file not found. Please call the Rust /fetch API first."
   }
   ```

2. **Fetch and persist posts concurrently via Rust:**
   ```bash
   curl -i http://localhost:8082/fetch
   ```
   Fetches `https://jsonplaceholder.typicode.com/posts/1` and `https://jsonplaceholder.typicode.com/posts/2` concurrently and writes the combined array to `data/posts.json`.

3. **Serve persisted posts via Go:**
   ```bash
   curl -i http://localhost:8080/serve
   ```
   Returns `200 OK` with `Content-Type: application/json` and the JSON array from `data/posts.json`.
