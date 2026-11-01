# rust-api-compare

The same in-memory Todo REST API written in three Rust web frameworks (axum, actix-web, Rocket), benchmarked in Docker on a small server budget: **1 or 2 CPU cores and 1 GB of RAM**.

## TL;DR

| 1 CPU, 1 GB RAM | actix-web | axum | Rocket |
|---|---|---|---|
| GET req/s (100 connections) | **67k** | 47k | 34k |
| GET req/s (1000 connections) | **58k** | 45k | 31k |
| GET p99 latency (1000 connections) | **19 ms** | 156 ms | 172 ms |
| POST req/s (100 connections) | **124k** | 113k | 71k |
| Idle RAM | 1.4 MB | **0.9 MB** | 1.0 MB |

- **actix-web** had the highest throughput and the most even latency in every test.
- **axum** came second, about 70% of actix's GET throughput, with a low median but a long tail under heavy load.
- **Rocket** came third, about half of actix's throughput, but it's still tens of thousands of requests per second on one core.
- **RAM is not the limit.** Every server idled at about 1 MB and stayed under 50 MB with 1000 open connections.

Full results are [below](#results).

## The API (same on all three)

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check, returns `OK` |
| GET | `/todos` | List all todos (sorted by id) |
| GET | `/todos/{id}` | Get one todo, `404` if missing |
| POST | `/todos` `{"title":"..."}` | Create a todo |
| DELETE | `/todos/{id}` | Delete a todo, `204` |

## Projects

| Project | Framework | Port |
|---|---|---|
| `axum-api` | axum 0.8 + tokio | 3001 |
| `actix-api` | actix-web 4 | 3002 |
| `rocket-api` | Rocket 0.5 | 3003 |

To keep the comparison fair, all three:

- store todos in a `Mutex<HashMap<u64, Todo>>`, with an `AtomicU64` for ids
- use the framework's default worker count, which follows the CPU limit (`available_parallelism()` respects the cgroup and cpuset limits, so 1 CPU means 1 worker)
- log nothing per request (Rocket's logging is turned off explicitly)
- build with `--release` and `lto = true`

## Run one locally

```bash
cd axum-api && cargo run --release
```

## Benchmark

Requirements: Docker, [oha](https://github.com/hatoo/oha) (`cargo install oha`) and Python 3.

```bash
./bench.sh
```

What it does:

1. Builds a Docker image per framework from the shared multi-stage `Dockerfile`.
2. For each CPU config and each framework, starts the container with `--cpuset-cpus` (pinned cores), `--memory=1g --memory-swap=1g` (hard RAM cap, no swap) and `--network host` (so docker-proxy doesn't add overhead).
3. Adds 100 todos, then warms up for 3 s.
4. Runs `GET /todos` at 50, 100, 500 and 1000 connections, then `POST /todos` at 100 connections. Each run takes 10 s.
5. Records peak memory from the container's cgroup (`memory.peak`).
6. Writes raw oha JSON to `results/` and a table to `results/summary.md`.

oha is pinned to separate cores (`taskset`), and the hyperthread siblings of the server's cores are left idle, so the load generator doesn't steal CPU from the server.

Settings can be changed with environment variables:

```bash
DURATION=30s MEMORY=512m CPU_CONFIGS="0" CONCURRENCY="100 1000" ./bench.sh
```

| Variable | Default | Meaning |
|---|---|---|
| `DURATION` | `10s` | Length of each oha run |
| `MEMORY` | `1g` | Container RAM cap (swap disabled) |
| `CPU_CONFIGS` | `"0 0,1"` | Space-separated cpusets, one test pass per entry |
| `CONCURRENCY` | `"50 100 500 1000"` | Connection counts for the GET runs |
| `OHA_CPUS` | `2-5,8-11` | Cores for the load generator |

Change `CPU_CONFIGS` and `OHA_CPUS` to match your CPU (`lscpu -e=CPU,CORE`).

## Results

Run on 2 November 2026. Machine: AMD Ryzen 5 8645HS (6 cores, 12 threads), Linux 6.14, Docker 29.3, Rust stable (`rust:1-bookworm`), oha 1.16.

`GET /todos` returns 100 todos (about 8 KB of JSON), so the GET results measure cloning and serializing as much as routing.

| CPU | Method | Conc | Framework | Req/s | p50 ms | p99 ms | Errors | Idle MB | Peak MB |
|---|---|---|---|---|---|---|---|---|---|
| 1 | GET | 50 | actix | 67,286 | 0.73 | 0.95 | 0 | 1.4 | 4.7 |
| 1 | GET | 50 | axum | 47,529 | 1.04 | 1.66 | 0 | 0.9 | 5.5 |
| 1 | GET | 50 | rocket | 33,727 | 1.66 | 3.01 | 0 | 1.0 | 6.8 |
| 1 | GET | 100 | actix | 67,205 | 1.46 | 2.94 | 0 | 1.4 | 5.0 |
| 1 | GET | 100 | axum | 47,328 | 2.04 | 3.52 | 0 | 0.9 | 5.5 |
| 1 | GET | 100 | rocket | 33,792 | 2.96 | 4.85 | 0 | 1.0 | 6.9 |
| 1 | GET | 500 | actix | 62,093 | 7.82 | 10.42 | 0 | 1.4 | 14.9 |
| 1 | GET | 500 | axum | 46,040 | 4.86 | 65.21 | 0 | 0.9 | 18.7 |
| 1 | GET | 500 | rocket | 31,494 | 7.00 | 74.76 | 0 | 1.0 | 21.3 |
| 1 | GET | 1000 | actix | 58,279 | 16.67 | 19.23 | 0 | 1.4 | 28.1 |
| 1 | GET | 1000 | axum | 44,788 | 5.02 | 156.07 | 0 | 0.9 | 36.8 |
| 1 | GET | 1000 | rocket | 31,459 | 6.96 | 171.89 | 0 | 1.0 | 37.6 |
| 1 | POST | 100 | actix | 123,745 | 0.78 | 1.22 | 0 | 1.4 | 179.1 |
| 1 | POST | 100 | axum | 113,489 | 0.85 | 1.42 | 0 | 0.9 | 179.2 |
| 1 | POST | 100 | rocket | 70,511 | 1.40 | 2.96 | 0 | 1.0 | 99.8 |
| 2 | GET | 50 | actix | 128,932 | 0.38 | 0.52 | 0 | 2.2 | 5.2 |
| 2 | GET | 50 | axum | 81,192 | 0.61 | 0.96 | 0 | 1.0 | 5.5 |
| 2 | GET | 50 | rocket | 62,931 | 0.81 | 1.39 | 0 | 1.2 | 7.6 |
| 2 | GET | 100 | actix | 128,872 | 0.76 | 1.18 | 0 | 2.2 | 5.4 |
| 2 | GET | 100 | axum | 80,511 | 1.23 | 2.61 | 0 | 1.0 | 6.1 |
| 2 | GET | 100 | rocket | 63,736 | 1.64 | 3.18 | 0 | 1.2 | 8.8 |
| 2 | GET | 500 | actix | 123,129 | 3.91 | 6.30 | 0 | 2.2 | 15.7 |
| 2 | GET | 500 | axum | 76,175 | 5.54 | 18.46 | 0 | 1.0 | 18.3 |
| 2 | GET | 500 | rocket | 60,220 | 6.25 | 27.28 | 0 | 1.2 | 25.6 |
| 2 | GET | 1000 | actix | 109,103 | 8.90 | 10.90 | 0 | 2.2 | 28.9 |
| 2 | GET | 1000 | axum | 65,114 | 6.86 | 55.76 | 0 | 1.0 | 36.4 |
| 2 | GET | 1000 | rocket | 57,171 | 6.85 | 76.68 | 0 | 1.2 | 46.3 |
| 2 | POST | 100 | actix | 236,629 | 0.30 | 0.86 | 0 | 2.2 | 354.6 |
| 2 | POST | 100 | axum | 217,888 | 0.45 | 0.75 | 0 | 1.0 | 358.6 |
| 2 | POST | 100 | rocket | 133,975 | 0.73 | 1.33 | 0 | 1.2 | 180.4 |

### Notes

- **Scaling:** every framework nearly doubles its throughput going from 1 to 2 cores.
- **Tail latency:** at 500 and 1000 connections, axum and Rocket have a lower median than actix but a much higher p99. Most requests are fast, but some wait a long time. actix keeps p50 and p99 close together.
- **POST memory** measures the HashMap filling up (over a million todos in 10 s), not framework overhead. Rocket's peak is lower only because it handled fewer POSTs.
- **No errors and no OOM kills** in any run.

### Caveats

- These numbers come from a single run on a laptop, so expect ±5 to 10% from CPU boost and heat. Run it a few times before trusting small gaps.
- The test runs over localhost, so real network latency is missing.
- A real app with a database, auth and templates will be much slower, and its bottleneck is usually the database, not the framework.
