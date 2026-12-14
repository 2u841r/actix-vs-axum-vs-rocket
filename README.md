# rust-api-compare

The same in-memory Todo REST API written in three Rust web frameworks (axum, actix-web, Rocket), benchmarked in Docker on a small server budget: **1 or 2 CPU cores and 1 GB of RAM**. It was run three times: on a laptop over localhost, on an AWS `c7i.xlarge` in Mumbai over a real network, and on a `t4g.micro` (2 Graviton2 cores, 1 GB of RAM in total) in Mumbai.

## TL;DR

| 1 CPU, 1 GB RAM | [actix-web](https://github.com/actix/actix-web) | [axum](https://github.com/tokio-rs/axum) | [Rocket](https://github.com/rwf2/Rocket) |
|---|---|---|---|
| GET req/s, 100 conn (laptop / c7i / t4g) | **67k** / **66k** / **30k** | 47k / 48k / 28k | 34k / 40k / 16k |
| GET req/s, 1000 conn (laptop / c7i / t4g) | **58k** / **64k** / **28k** | 45k / 42k / 24k | 31k / 36k / 13k |
| GET p99, 1000 conn (laptop / c7i / t4g) | **19** / **16** / **39 ms** | 156 / 142 / 148 ms | 172 / 165 / 303 ms |
| POST req/s, 100 conn (laptop / c7i / t4g) | **124k** / **171k** / **64k** | 113k / 151k / 56k | 71k / 73k / 28k |
| Idle RAM (laptop / c7i / t4g) | 1.4 / 2.1 / 4.4 MB | **0.9** / **1.7** / 4.6 MB | 1.0 / 2.0 / **1.4** MB |

- c7i: server on a `c7i.xlarge` (Intel), load generator on a separate `c7i.2xlarge`, both spot instances in `ap-south-1` (Mumbai).
- t4g: server on a `t4g.micro` (Graviton2, Arm, 1 GB in total), load generator on a separate `c7i.xlarge`, same region.

- **actix-web** had the highest throughput and the most even latency in every test.
- **axum** came second, about 70% of actix's GET throughput, with a low median but a long tail under heavy load.
- **Rocket** came third, about half of actix's throughput, but it's still tens of thousands of requests per second on one core.
- **RAM is not the limit.** Every server idled at about 1 to 5 MB and stayed under 50 MB with 1000 open connections.
- **AWS confirms the laptop ranking** for 1 CPU. On 2 CPUs, axum was unstable at 500+ connections: between runs it switched between about 44k and about 78k req/s.
- **On a t4g.micro** one core does about half of a c7i core. The ranking holds, but axum comes within 8% of actix, and Rocket falls to about half of axum and barely scales from 1 to 2 cores.

Full results are [below](#results-laptop), with the AWS runs [on c7i](#results-aws-ec2-mumbai) and [on t4g.micro](#results-aws-t4gmicro-mumbai) after them.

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
| `axum-api` | [axum 0.8 + tokio](https://github.com/tokio-rs/axum) | 3001 |
| `actix-api` | [actix-web 4](https://github.com/actix/actix-web) | 3002 |
| `rocket-api` | [Rocket 0.5](https://github.com/rwf2/Rocket) | 3003 |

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

### On AWS (two machines)

`aws/` runs the same workload with the server and the load generator on separate EC2 instances, so requests cross a real network instead of localhost. Both instances are driven with SSM Run Command, so no SSH port is opened.

| File | Role |
|---|---|
| `aws/user-data-server.sh` | Installs Docker and git, clones this repo, builds the three images |
| `aws/user-data-server-t4g.sh` | Same, for a 1 GB `t4g.micro`: adds a 4 GB swapfile for the build, then removes it before benchmarking |
| `aws/user-data-load.sh` | Installs oha 1.16.0 |
| `aws/ssm.sh` | Runs a shell command on an instance via SSM and prints its output |
| `aws/bench-aws.sh` | Same steps as `bench.sh`, split across the two hosts |

Setup used for the results below:

- Region `ap-south-1` (Mumbai), AZ `ap-south-1b`, both instances in one cluster placement group
- Server: `c7i.xlarge` spot (4 vCPU = 2 physical cores, Intel Xeon Sapphire Rapids, 8 GB), Amazon Linux 2023
- Load generator: `c7i.2xlarge` spot (8 vCPU, 16 GB), Amazon Linux 2023
- vCPUs 0/2 and 1/3 are hyperthread pairs, so the server is pinned to `0` (1 CPU) or `0,1` (2 CPUs) and vCPUs 2 and 3 stay idle
- Instance profile with only `AmazonSSMManagedInstanceCore`, IMDSv2 required, encrypted gp3 root volume, and a security group that only allows ports 3001 to 3003 from itself

```bash
# after launching both instances with the user data above
SRV=i-xxxx LOAD=i-yyyy ./aws/bench-aws.sh
```

Setup for the `t4g.micro` run:

- Region `ap-south-1` (Mumbai), AZ `ap-south-1c` (the other two AZs had no `t4g.micro` capacity), no placement group
- Server: `t4g.micro` on-demand (2 vCPU = 2 Graviton2 cores, no hyperthreads, 1 GB in total), Amazon Linux 2023 arm64, **unlimited CPU credit mode**, built with `aws/user-data-server-t4g.sh`
- Load generator: `c7i.xlarge` on-demand (4 vCPU, 8 GB), Amazon Linux 2023
- Same instance profile, IMDSv2, encrypted gp3 volumes and security group rules as above

```bash
SRV=i-xxxx LOAD=i-yyyy OUT=../results-aws-t4g ./aws/bench-aws.sh
```

## Results (laptop)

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

- The laptop numbers come from a single run, so expect ±5 to 10% from CPU boost and heat. Run it a few times before trusting small gaps.
- The laptop test runs over localhost, so real network latency is missing. The AWS run below covers that.
- A real app with a database, auth and templates will be much slower, and its bottleneck is usually the database, not the framework.

## Results (AWS EC2, Mumbai)

Run on 2 November 2026. Server `c7i.xlarge`, load generator `c7i.2xlarge`, same AZ and cluster placement group, private IPs, oha 1.16. Raw JSON is in `results-aws/`.

| CPU | Method | Conc | Framework | Req/s | p50 ms | p99 ms | Errors | Idle MB | Peak MB |
|---|---|---|---|---|---|---|---|---|---|
| 1 | GET | 50 | actix | 66,304 | 0.75 | 0.90 | 0 | 2.1 | 8.6 |
| 1 | GET | 50 | axum | 48,185 | 1.06 | 1.35 | 0 | 1.7 | 9.3 |
| 1 | GET | 50 | rocket | 40,724 | 1.26 | 1.74 | 0 | 2.0 | 9.4 |
| 1 | GET | 100 | actix | 66,252 | 1.50 | 1.68 | 0 | 2.1 | 8.6 |
| 1 | GET | 100 | axum | 47,784 | 2.12 | 2.41 | 0 | 1.7 | 9.3 |
| 1 | GET | 100 | rocket | 40,390 | 2.57 | 3.28 | 0 | 2.0 | 9.5 |
| 1 | GET | 500 | actix | 64,050 | 7.72 | 8.22 | 0 | 2.1 | 16.2 |
| 1 | GET | 500 | axum | 44,012 | 5.27 | 56.87 | 0 | 1.7 | 19.2 |
| 1 | GET | 500 | rocket | 36,693 | 5.83 | 71.22 | 0 | 2.0 | 20.7 |
| 1 | GET | 1000 | actix | 63,885 | 15.41 | 16.27 | 0 | 2.1 | 28.5 |
| 1 | GET | 1000 | axum | 42,090 | 5.54 | 141.76 | 0 | 1.7 | 36.4 |
| 1 | GET | 1000 | rocket | 36,304 | 5.89 | 164.54 | 0 | 2.0 | 37.6 |
| 1 | POST | 100 | actix | 171,394 | 0.57 | 0.72 | 0 | 2.1 | 179.3 |
| 1 | POST | 100 | axum | 150,572 | 0.65 | 0.77 | 0 | 1.7 | 181.2 |
| 1 | POST | 100 | rocket | 73,327 | 1.37 | 1.56 | 0 | 2.0 | 101.3 |
| 2 | GET | 50 | actix | 110,608 | 0.45 | 0.53 | 0 | 3.3 | 8.8 |
| 2 | GET | 50 | axum | 79,361 | 0.64 | 0.94 | 0 | 1.9 | 8.9 |
| 2 | GET | 50 | rocket | 59,980 | 0.83 | 1.26 | 0 | 2.1 | 9.7 |
| 2 | GET | 100 | actix | 111,959 | 0.88 | 1.04 | 0 | 3.3 | 8.8 |
| 2 | GET | 100 | axum | 79,327 | 1.27 | 1.87 | 0 | 1.9 | 9.8 |
| 2 | GET | 100 | rocket | 61,285 | 1.62 | 2.71 | 0 | 2.1 | 10.3 |
| 2 | GET | 500 | actix | 112,697 | 4.38 | 4.91 | 0 | 3.3 | 15.6 |
| 2 | GET | 500 | axum | 44,231 | 10.05 | 26.97 | 0 | 1.9 | 20.2 |
| 2 | GET | 500 | rocket | 61,327 | 6.53 | 26.57 | 0 | 2.1 | 23.7 |
| 2 | GET | 1000 | actix | 107,731 | 9.00 | 10.47 | 0 | 3.3 | 29.0 |
| 2 | GET | 1000 | axum | 43,867 | 11.17 | 64.99 | 0 | 1.9 | 36.2 |
| 2 | GET | 1000 | rocket | 58,774 | 6.83 | 75.44 | 0 | 2.1 | 43.1 |
| 2 | POST | 100 | actix | 286,742 | 0.37 | 0.57 | 0 | 3.3 | 354.9 |
| 2 | POST | 100 | axum | 228,708 | 0.43 | 0.79 | 0 | 1.9 | 359.1 |
| 2 | POST | 100 | rocket | 113,680 | 0.88 | 1.32 | 0 | 2.1 | 180.3 |

### Notes

- **1 CPU matches the laptop.** actix 66k, axum 48k, Rocket 40k req/s at 100 connections. Rocket did about 20% better here than on the laptop, and the order is the same.
- **POST is faster on AWS** (actix 171k vs 124k on the laptop), likely because the load generator has a whole machine to itself.
- **axum on 2 CPUs is unstable at high connection counts.** In the main run it dropped to about 44k req/s at 500 and 1000 connections, below Rocket. Two re-runs (`results-aws/axum-2cpu-rerun1` and `rerun2`) gave:

  | Run | c=100 | c=500 | c=1000 |
  |---|---|---|---|
  | main | 79,327 | 44,231 | 43,867 |
  | rerun 1 | 80,642 | 76,913 | 43,217 |
  | rerun 2 | 80,250 | 81,166 | 76,492 |

  It lands at either about 44k or about 78k, not in between. actix and Rocket stayed within a few percent across connection counts. I haven't found the cause yet.
- **No errors and no OOM kills** in any run.

## Results (AWS t4g.micro, Mumbai)

Run on 14 December 2026. Server `t4g.micro` (Graviton2, 2 cores, 1 GB in total), load generator `c7i.xlarge`, same AZ, private IPs, oha 1.16. Raw JSON is in `results-aws-t4g/`.

| CPU | Method | Conc | Framework | Req/s | p50 ms | p99 ms | Errors | Idle MB | Peak MB |
|---|---|---|---|---|---|---|---|---|---|
| 1 | GET | 50 | actix | 26,351 | 1.91 | 2.29 | 0 | 4.4 | 10.5 |
| 1 | GET | 50 | axum | 24,144 | 1.86 | 3.39 | 0 | 4.6 | 10.6 |
| 1 | GET | 50 | rocket | 17,200 | 3.02 | 4.20 | 0 | 1.4 | 8.7 |
| 1 | GET | 100 | actix | 29,880 | 3.31 | 4.11 | 0 | 4.4 | 10.7 |
| 1 | GET | 100 | axum | 27,641 | 3.64 | 4.29 | 0 | 4.6 | 10.7 |
| 1 | GET | 100 | rocket | 15,753 | 6.48 | 8.74 | 0 | 1.4 | 9.1 |
| 1 | GET | 500 | actix | 28,166 | 17.51 | 20.68 | 0 | 4.4 | 18.3 |
| 1 | GET | 500 | axum | 24,753 | 12.34 | 45.24 | 0 | 4.6 | 18.8 |
| 1 | GET | 500 | rocket | 14,134 | 17.88 | 117.95 | 0 | 1.4 | 20.3 |
| 1 | GET | 1000 | actix | 27,974 | 35.00 | 39.15 | 0 | 4.4 | 30.9 |
| 1 | GET | 1000 | axum | 23,615 | 11.50 | 147.78 | 0 | 4.6 | 33.1 |
| 1 | GET | 1000 | rocket | 13,491 | 18.96 | 302.96 | 0 | 1.4 | 37.0 |
| 1 | POST | 100 | actix | 64,161 | 1.38 | 2.59 | 0 | 4.4 | 94.4 |
| 1 | POST | 100 | axum | 56,244 | 1.68 | 4.03 | 0 | 4.6 | 99.3 |
| 1 | POST | 100 | rocket | 27,628 | 3.63 | 4.72 | 0 | 1.4 | 64.0 |
| 2 | GET | 50 | actix | 49,824 | 1.00 | 1.36 | 0 | 3.8 | 9.7 |
| 2 | GET | 50 | axum | 41,136 | 1.23 | 1.82 | 0 | 1.2 | 7.3 |
| 2 | GET | 50 | rocket | 26,313 | 1.86 | 3.00 | 0 | 1.6 | 9.4 |
| 2 | GET | 100 | actix | 49,780 | 1.98 | 2.74 | 0 | 3.8 | 10.0 |
| 2 | GET | 100 | axum | 41,911 | 2.39 | 3.69 | 0 | 1.2 | 7.7 |
| 2 | GET | 100 | rocket | 20,614 | 4.84 | 8.06 | 0 | 1.6 | 9.4 |
| 2 | GET | 500 | actix | 46,334 | 10.64 | 13.29 | 0 | 3.8 | 17.2 |
| 2 | GET | 500 | axum | 40,831 | 11.45 | 22.14 | 0 | 1.2 | 16.6 |
| 2 | GET | 500 | rocket | 17,480 | 27.32 | 55.41 | 0 | 1.6 | 22.5 |
| 2 | GET | 1000 | actix | 46,245 | 21.18 | 29.44 | 0 | 3.8 | 30.3 |
| 2 | GET | 1000 | axum | 37,732 | 23.47 | 46.34 | 0 | 1.2 | 31.3 |
| 2 | GET | 1000 | rocket | 16,190 | 62.14 | 132.90 | 0 | 1.6 | 42.1 |
| 2 | POST | 100 | actix | 125,909 | 0.83 | 1.28 | 0 | 3.8 | 181.3 |
| 2 | POST | 100 | axum | 97,524 | 1.00 | 1.89 | 0 | 1.2 | 183.1 |
| 2 | POST | 100 | rocket | 46,024 | 2.16 | 3.35 | 0 | 1.6 | 103.2 |

### Notes

- **One Graviton2 core does about half of a c7i core.** At 100 connections on 1 CPU: actix 30k vs 66k, axum 28k vs 48k, Rocket 16k vs 40k.
- **axum is close to actix here.** On 1 CPU it is 8% behind at 100 connections (it was 28% behind on c7i). actix still has the tighter tail: 39 ms p99 at 1000 connections vs 148 ms.
- **Rocket scales poorly on this box.** From 1 to 2 CPUs at 1000 connections it goes from 13.5k to 16.2k, while actix goes from 28k to 46k. With only 2 cores, the kernel, Docker and network interrupts share both cores with the server; that may hurt Rocket most, but it is not confirmed.
- **No axum instability on 2 CPUs** in this run (41.9k, 40.8k, 37.7k at 100, 500, 1000 connections). It is a single run.
- **CPU credits:** the credit balance was 0 for the whole run (unlimited instances start with none) and about 16 surplus credits were spent, roughly $0.01. In standard credit mode this benchmark would be throttled to the 10% baseline.
- **Network:** the load generator peaked around 16% CPU (CloudWatch, 5 minute periods). On the server, `ethtool -S ens5` showed `bw_out_allowance_exceeded: 0`, `bw_in_allowance_exceeded: 6834` and `pps_allowance_exceeded: 1636`, so inbound brushed against the instance's network limit, which may have trimmed the high connection runs slightly.
- **No errors and no OOM kills** in any run.
