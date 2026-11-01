# rust-api-compare

Identical in-memory Todo REST API implemented in three Rust web frameworks, for comparing ergonomics and performance.

## The API (same on all three)

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check → `"OK"` |
| GET | `/todos` | List all todos |
| GET | `/todos/{id}` | Get one todo |
| POST | `/todos` `{"title":"..."}` | Create todo |
| DELETE | `/todos/{id}` | Delete todo (204) |

## Projects

| Project | Framework | Port |
|---|---|---|
| `axum-api` | axum 0.8 + tokio | 3001 |
| `actix-api` | actix-web 4 | 3002 |
| `rocket-api` | rocket 0.5 | 3003 |

## Run

```bash
cd axum-api && cargo run --release   # etc.
```

## Benchmark

```bash
# with wrk
wrk -t8 -c100 -d10s http://localhost:3001/todos
wrk -t8 -c100 -d10s http://localhost:3002/todos
wrk -t8 -c100 -d10s http://localhost:3003/todos

# or with hey
hey -z 10s -c 100 http://localhost:3001/todos
```

All projects use `Mutex<HashMap>` for shared state (a fair, equal comparison) and `lto = true` in release.
