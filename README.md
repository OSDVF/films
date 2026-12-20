# films

A film **watch recording** app: Vue 3 frontend + Rust (axum) REST backend, with
PostgreSQL for storage and protobuf for the wire format.

```
proto/record.proto        single source of truth for transport objects
backend/                  Rust REST API (axum + SeaORM + prost)
frontend/                 Vue 3 SPA (logic only, no UI yet)
scripts/dev.ts            host-side dev runner (backend + frontend)
docker-compose.yml        db + backend + frontend
```

## Prerequisites

- [bun](https://bun.sh) — scripts, frontend and codegen driver
- Rust toolchain — host-side backend
- `protoc` — protobuf compiler used by the frontend codegen
- Docker + Docker Compose — the PostgreSQL container (always) and the full
  docker stack

## Scripts (root `package.json`)

| script            | what it does                                                            |
| ----------------- | ----------------------------------------------------------------------- |
| `bun run gen`     | regenerate protobuf bindings for backend (`cargo build`) and frontend   |
| `bun run gen:backend`  | build the backend, which runs `prost-build` over `proto/record.proto` |
| `bun run gen:frontend` | generate TypeScript bindings into `frontend/src/gen`                |
| `bun run infra`   | start **only** the `db` Docker service (PostgreSQL)                     |
| `bun run dev`     | `gen`, then run backend + frontend **on the host**                      |
| `bun run docker`  | `gen`, then run the whole stack inside Docker (`up --build`)            |

The `dev` and `docker` scripts depend on `gen`, so the generated bindings are
always up to date before anything starts.

## Ports (`.env`)

Both docker compose and `bun run dev` read the root `.env` file:

```sh
DB_PORT=5433        # host port of the PostgreSQL container (default 5432)
API_PORT=8081       # host port of the backend (default 8080)
DATABASE_URL=postgres://films:films@localhost:5433/films   # host-mode backend DSN
ADDR=127.0.0.1:8081 # host-mode backend bind address
VITE_API_URL=http://localhost:8081  # where the frontend finds the API
```

The non-default values exist because this machine already runs another stack
on `5432`/`8080`; delete the file (or edit it) to fall back to the defaults.

## Development on the host

```sh
bun run infra   # PostgreSQL in Docker (port from .env, 5433 here)
bun run dev     # generates proto bindings, then runs:
                #   backend  -> http://localhost:8081  (cargo run)
                #   frontend -> http://localhost:5173   (vite)
```

The backend connects to the `DATABASE_URL` from `.env`
(`postgres://films:films@localhost:5433/films` by default) and binds `ADDR`
(`127.0.0.1:8080` by default).

## Everything in Docker

```sh
bun run docker  # generates proto bindings on the host, then docker compose up --build
```

- `db` — `postgres:17-alpine`, volume `db-data`, health-checked, published on
  `127.0.0.1:${DB_PORT}`
- `backend` — multi-stage `backend/Dockerfile` build, listens on `0.0.0.0:8080`
  inside the container, published on `127.0.0.1:${API_PORT}`
- `frontend` — `oven/bun:1` image, `bun install && bun run dev --host 0.0.0.0`
  with `./frontend` bind-mounted, Vite on `0.0.0.0:5173` (host port `${FE_PORT:-5173}`)

## REST API

All request and response bodies are **protobuf** messages (content type
`application/x-protobuf`) defined in `proto/record.proto`. Request bodies can
also be sent as **JSON** (`Content-Type: application/json`) following the
proto3 JSON mapping (e.g. `date` as an RFC 3339 string, `int64` fields as JSON
strings, and fields equal to their default value — such as `rating` 0 —
omitted entirely). Responses are protobuf by default, or JSON when the request
sends `Accept: application/json`.

```proto
message Record {
  int64 id = 1;                        // server-assigned
  string name = 2;
  google.protobuf.Timestamp date = 3;  // when the film was watched
  int32 rating = 4;                    // 0..5
  string description = 5;             // free-form notes
}

// Compact projection returned by the list endpoint (description omitted).
message RecordMinified {
  int64 id = 1;
  string name = 2;
  google.protobuf.Timestamp date = 3;
  int32 rating = 4;
}
```

| method   | endpoint       | body            | response                     |
| -------- | -------------- | --------------- | ---------------------------- |
| `GET`    | `/record`      | –               | `ListRecordsResponse` (`RecordMinified` items + `total`/`page`/`page_size`) |
| `GET`    | `/record/{id}` | –               | `Record`                     |
| `POST`   | `/record`      | `Record`        | `Record` (with id), `201`    |
| `PUT`    | `/record/{id}` | `Record`        | `Record` (full replacement)  |
| `PATCH`  | `/record/{id}` | `RecordPatch`   | `Record` (fields updated)    |
| `DELETE` | `/record/{id}` | –               | `DeleteRecordResponse`       |

`GET /record` takes `page` (1-based, default `1`) and `page_size` (`1..=100`,
default `20`) as query-string parameters.

Failures return the matching HTTP status with an `ErrorResponse` protobuf body
(`400` invalid payload/rating outside 0–5, `404` unknown id, `500` database
error).

### API reference

An interactive **Swagger UI** for these endpoints is served by backend at `/docs`, with
the raw OpenAPI document at `/api-docs/openapi.json`. It is generated by
`utoipa` from the `#[utoipa::path]` annotations on the handlers in
`backend/src/api.rs` plus the schema stamps `backend/build.rs` applies to the
prost-generated types, so it tracks the code and `proto/record.proto`.

## Codegen

- **Backend**: `backend/build.rs` runs `prost-build` (and `pbjson-build` for
  the JSON serde impls) on `proto/record.proto`; the bindings are emitted into
  `OUT_DIR` and included from `backend/src/proto.rs`. Triggered by any
  `cargo build` (`bun run gen:backend`).
- **Frontend**: `bun run gen:frontend` invokes `protoc` with the
  `protoc-gen-ts_proto` plugin (ts-proto) and writes `frontend/src/gen/record.ts`.

After changing `proto/record.proto`, run `bun run gen` once — both `dev` and
`docker` do this for you.

## Checks & pre-commit hook

| script                | what it checks                                              |
| --------------------- | ----------------------------------------------------------- |
| `bun run lint:proto`  | protobuf linting (`buf lint` against `buf.yaml`)            |
| `bun run format:proto`| rewrite `proto/**/*.proto` in canonical `buf format` style   |
| `bun run check:proto` | proto lint + `buf format --diff --exit-code`                |
| `bun run check:backend` | `cargo fmt --check` + `cargo clippy --all-targets -- -D warnings` |
| `bun run check:frontend` | eslint + oxlint (autofixes) + `vue-tsc` type-check        |
| `bun run check`       | all of the above                                            |

The same suite runs as a git pre-commit hook. Install it once per clone:

```sh
bun run hooks   # git config core.hooksPath .githooks
```

After that, `git commit` runs `bun run check` and blocks the commit on any
failure. Bypass it when you must:

```sh
SKIP_CHECKS=1 git commit ...
```

> `check:frontend` runs the lint scripts with `--fix`, so they may rewrite
> files in your worktree — re-stage them if that happens.

## Frontend logic (no UI)

- `src/api/client.ts` — fetch wrapper speaking protobuf over REST
- `src/api/records.ts` — typed CRUD calls for `/record`
- `src/stores/records.ts` — Pinia store holding the records, loading/mutating
  them through the API and surfacing `loading` / `error` state

## Tests

```sh
cd frontend
bun run test:unit   # vitest (jsdom)
```

`src/__tests__/records-api.smoke.spec.ts` is an opt-in integration test that
exercises the whole CRUD cycle against a running backend; it only executes
when `VITE_API_URL` is set:

```sh
VITE_API_URL=http://localhost:8081 bunx vitest run records-api
```
