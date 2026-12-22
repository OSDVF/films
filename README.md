# films

A film **watch recording** app: Vue 3 frontend + Rust (axum) REST backend, with
PostgreSQL for storage and protobuf for the wire format.

```
proto/record.proto        single source of truth for transport objects
backend/                  Rust REST API (axum + SeaORM + prost)
frontend/                 Vue 3 SPA (logic only)
scripts/dev.ts            host-side dev runner (backend + frontend)
docker-compose.yml        db + backend + frontend
```

## Prerequisites

- [bun](https://bun.sh) — scripts, frontend and codegen driver
- Rust toolchain — host-side backend
- `buf` — proto lint/format and the frontend codegen (`buf generate`)
- Docker + Docker Compose — the PostgreSQL container (always) and the full
  docker stack

## Scripts (root `package.json`)

| script            | what it does                                                            |
| ----------------- | ----------------------------------------------------------------------- |
| `bun run gen`     | regenerate protobuf bindings for backend (`cargo build`) and frontend (`buf generate`) |
| `bun run gen:backend`  | build the backend, which compiles every `.proto` in `proto/`       |
| `bun run gen:frontend` | generate TypeScript bindings into `frontend/src/gen`                |
| `bun run infra`   | start **only** the `db` Docker service (PostgreSQL)                     |
| `bun run seed`    | insert pseudo-random records: `bun run seed [count] [seed]`             |
| `bun run test:smoke` | opt-in API integration test against a running backend               |
| `bun run dev`     | `gen`, then run backend + frontend **on the host**                      |
| `bun run preview` | `gen`, then build the frontend and serve the static bundle (no hot reload) |
| `bun run docker`  | `gen`, then run the whole stack inside Docker (`up --build`)            |
| `bun run check`   | proto lint/format, backend fmt + clippy, frontend lint + type-check     |
| `bun run audit`   | vulnerability scan: `cargo audit` + `bun audit`                         |
| `bun run outdated`| available updates: `cargo outdated` + `bun outdated`                    |
| `bun run update`  | update lockfiles within declared ranges: `cargo update` + `bun update`  |

The `dev` and `docker` scripts depend on `gen`, so the generated bindings are
always up to date before anything starts. `audit`/`outdated` use
`cargo-audit`/`cargo-outdated`; the script prints the `cargo install` command
when either is missing.

## Ports (`.env`)

Both docker compose and `bun run dev` read the root `.env` file (`.env.example`
documents every variable; `.env` itself is gitignored):

```sh
DB_PORT=5433        # host port of the PostgreSQL container (default 5432)
API_PORT=8081       # host port of the backend (default 8080)
FE_PORT=5173        # host port of the Vite dev server
DATABASE_URL=postgres://films:films@localhost:5433/films   # host-mode backend DSN
ADDR=127.0.0.1:8081 # host-mode backend bind address
VITE_API_URL=http://localhost:8081  # where the frontend finds the API
MAX_STATISTICS_MONTHS=12       # statistics range width (backend and frontend)
MAX_RATING=5                  # highest rating ("stars"), backend and frontend

DEFAULT_ADMIN_LOGIN=admin           # seeded at startup if this user is missing
DEFAULT_ADMIN_PASSWORD=choose-one   # stored only as an Argon2id hash
JWT_SECRET=at-least-32-characters   # signs the session tokens
JWT_TTL_SECS=3600                  # token/cookie lifetime
COOKIE_SECURE=false                # true whenever served over HTTPS
ENABLE_BASIC_AUTH=false            # accept HTTP Basic credentials
ENABLE_DOCS=true                   # serve /docs and /api-docs (default false)
CORS_ALLOWED_ORIGIN=http://localhost:5173
ALLOWED_HOSTS=localhost,127.0.0.1,::1
```

The non-default ports exist because this machine already runs another stack
on `5432`/`8080`; delete the file (or edit it) to fall back to the defaults.
The frontend reads this same `.env` (Vite `envDir`) and its build fails early
when `VITE_API_URL` is missing.

## Development on the host

```sh
bun run infra   # PostgreSQL in Docker (port from .env, 5433 here)
bun run dev     # generates proto bindings, then runs:
                #   backend  -> http://localhost:8081  (cargo run)
                #   frontend -> http://localhost:5173   (vite)
```

The backend requires `DATABASE_URL` (loaded from `.env` by `bun run dev`) and
binds `ADDR` (`127.0.0.1:8080` by default). The schema is created if missing
and the admin seeding run at startup.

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

**Every endpoint requires authentication** (including `/docs`), via any of:

- **HTTP Basic** (only when `ENABLE_BASIC_AUTH=true`) — `curl -u admin:your-password http://localhost:8081/record`
- **Bearer JWT** — `Authorization: Bearer <token>`
- **Session cookie** — the JWT set as an HttpOnly cookie by `POST /auth/login`

The single admin account is seeded at startup from `DEFAULT_ADMIN_LOGIN` /
`DEFAULT_ADMIN_PASSWORD` when no user with that login exists; the password is
stored as a salted Argon2id hash and there is no user management API.

`POST /auth/login` takes a `LoginRequest` (`login`, `password`), returns a
`LoginResponse` (`token`, `expiresAt`) and sets the session cookie;
`POST /auth/logout` clears it. Tokens are HS256 JWTs signed with `JWT_SECRET`
and expire after `JWT_TTL_SECS` (default one hour).

All request and response bodies are **protobuf** messages (content type
`application/x-protobuf`) defined in `proto/record.proto`. Request bodies can
also be sent as **JSON** (`Content-Type: application/json`) following the
proto3 JSON mapping (e.g. `date` as an RFC 3339 string, `int64` fields as JSON
strings, and fields equal to their default value — such as `rating` 0 —
omitted entirely). Any other content type is rejected with `415`. Responses
are protobuf by default, or JSON when the request sends
`Accept: application/json`.

```proto
message Record {
  int64 id = 1;                        // server-assigned
  string name = 2;
  google.protobuf.Timestamp date = 3;  // when the film was watched
  int32 rating = 4;                    // 0..MAX_RATING (default 5)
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
| `GET`    | `/statistics`  | –               | `StatisticsResponse` (per-month rating histogram, total and average) |
| `POST`   | `/auth/login`  | `LoginRequest`  | `LoginResponse` + session cookie |
| `POST`   | `/auth/logout` | –               | `204`, clears the session cookie |

`GET /record` takes `page` (1-based, default `1`, max `10000`), `page_size`
(`1..=100`, default `20`) and an optional `month` (`YYYY-MM`, UTC) as
query-string parameters. `name` is limited to 200 characters, `description` to
10000, and request bodies to 1 MiB.

Updates use optimistic concurrency: every read returns `Record.version`, which
must be sent back as `version` in the `PUT` body (or `RecordPatch.version` for
`PATCH`). The server increments it on success, answers `409 Conflict` when the
record changed in the meantime, and `400` when the version is missing.

`GET /statistics` takes `from` and `to` (`YYYY-MM`, both inclusive, at most 12
months apart). Every month in the range is returned, oldest first, zero-filled
when nothing was watched; each entry carries the rating histogram (index =
rating 0..MAX_RATING), the number of films and the average rating.

Failures return the matching HTTP status with an `ErrorResponse` protobuf body:

| status | meaning                                                                 |
| ------ | ----------------------------------------------------------------------- |
| `400`  | Invalid payload: bad field value, rating outside the configured range, missing `version`, bad month/range, … |
| `401`  | Missing or invalid credentials                                          |
| `403`  | Disallowed `Host` header                                                |
| `404`  | Unknown record id                                                       |
| `409`  | The record was modified concurrently (stale `version`)                   |
| `415`  | Unsupported content type                                                |
| `429`  | Rate limited                                                            |
| `500`  | Database or internal error — details are logged server-side only         |

### Security notes

- Credentials are checked against the Argon2id hash in the `users` table.
  Failed logins are throttled per client address (`AUTH_FAILURE_LIMIT`, default
  10 per `AUTH_FAILURE_WINDOW_SECS`, default 300) and every request is rate
  limited (`RATE_LIMIT_PER_MINUTE`, default 120).
- Session JWTs are HS256-signed with `JWT_SECRET` (required, at least 32
  characters), validated for issuer and expiry, and carried in an HttpOnly,
  `SameSite=Strict` cookie (`Secure` unless `COOKIE_SECURE=false`). Cookie auth
  assumes the frontend and API are on the same site; API clients should use
  the Bearer token or Basic auth instead. There is no revocation list:
  tokens stay valid until they expire, and rotating `JWT_SECRET` invalidates
  all of them.
- CORS only allows `CORS_ALLOWED_ORIGIN`, and the `Host` header must match
  `ALLOWED_HOSTS` (default loopback names) to block DNS rebinding.
- `401` responses carry a `WWW-Authenticate` challenge (`Basic` only when
  `ENABLE_BASIC_AUTH` is on, `Bearer` otherwise) except for requests marked
  `X-Requested-With: XMLHttpRequest`, which the SPA sends so browsers show the
  app's login page instead of their native credentials dialog.
- Basic auth and JWTs are bearer credentials: terminate TLS in front of the
  API before exposing it beyond localhost.
- SeaORM parameterizes all queries; there is no string-built SQL in the
  application code.
- The schema is bootstrapped at startup from the entities
  (`backend/src/schema.rs`), plus explicit defaults, indexes and CHECK
  constraints that entities cannot express. There is no migration tracking
  yet: the database is assumed to be clean while the architecture evolves.
  DB-level constraints back up the API-side validation.
- `/docs` is only mounted when `ENABLE_DOCS=true`.

### API reference

An interactive **Swagger UI** for these endpoints is served by backend at `/docs` (when
`ENABLE_DOCS=true`), with the raw OpenAPI document at `/api-docs/openapi.json`. It is
generated by `utoipa` from the `#[utoipa::path]` annotations on the handlers in
`backend/src/api.rs` plus the schema stamps `backend/build.rs` applies to the
prost-generated types, so it tracks the code and `proto/record.proto`.

## Codegen

- **Backend**: `backend/build.rs` runs `prost-build` (and `pbjson-build` for
  the JSON serde impls) on every `.proto` in `proto/`; the bindings are emitted
  into `OUT_DIR` and included from `backend/src/proto.rs`. Triggered by any
  `cargo build` (`bun run gen:backend`).
- **Frontend**: `bun run gen:frontend` runs `buf generate` (see
  `buf.gen.yaml`), which invokes the `protoc-gen-ts_proto` plugin (ts-proto)
  for every `.proto` in the module and writes `frontend/src/gen/*.ts`.

After changing a `.proto`, run `bun run gen` once — both `dev` and
`docker` do this for you.

## Checks & pre-commit hook

| script                | what it checks                                              |
| --------------------- | ----------------------------------------------------------- |
| `bun run lint:proto`  | protobuf linting (`buf lint` against `buf.yaml`)            |
| `bun run format:proto`| rewrite `proto/**/*.proto` in canonical `buf format` style   |
| `bun run check:proto` | proto lint + `buf format --diff --exit-code`                |
| `bun run check:backend` | `cargo fmt --check` + `cargo clippy --all-targets -- -D warnings` |
| `bun run check:frontend` | eslint + oxlint (autofixes) + `@vue/content-mapper` type-check   |
| `bun run check`       | all of the above                                            |
| `bun run secrets`     | leaked secrets in staged files (`secretlint`); `secrets:all` scans every tracked file |

The same suite runs as a git pre-commit hook. Install it once per clone:

```sh
bun run hooks   # git config core.hooksPath .githooks
```

After that, `git commit` runs `bun run check`, `bun run audit` and
`bun run secrets` (staged files only) and blocks the commit on any failure.
Bypass it when you must:

```sh
SKIP_CHECKS=1 git commit ...
```

> `check:frontend` runs the lint scripts with `--fix`, so they may rewrite
> files in your worktree — re-stage them if that happens.

## Frontend logic

- `src/api/client.ts` — fetch wrapper speaking protobuf over REST
- `src/api/records.ts` — typed CRUD calls for `/record`
- `src/components/Common/InlineEdit.vue` — click-to-edit / pencil-on-hover field used on the
  record page and in list rows; saves with `PATCH`
- `src/pages/[record]/edit.vue` — full-record form, kept to exercise the `PUT` endpoint
- `src/stores/records.ts` — Pinia store holding the records, loading/mutating
  them through the API and surfacing `loading` / `error` state

> The API requires authentication and the frontend has no login screen yet:
> the client already sends cookies (`credentials: 'include'`), so once a login
> screen calls `POST /auth/login` the session cookie will authenticate browser
> requests. Until then browser calls get `401`.

## Tests

```sh
cd frontend
bun run test:e2e    # playwright: browser end-to-end tests
```

The Playwright suite (`frontend/e2e`) stubs the API with the generated
protobuf codecs, so it needs no backend or database; it runs headless by
default (`HEADED=1` to watch). Rust tests run with `cd backend && cargo test`.

`src/__tests__/records-api.smoke.spec.ts` is an opt-in integration test that
exercises the whole CRUD cycle against a running backend. It needs
`VITE_API_URL` plus credentials (`API_USER`/`API_PASSWORD`, falling back to
`DEFAULT_ADMIN_LOGIN`/`DEFAULT_ADMIN_PASSWORD`), and the backend must accept
Basic auth (`ENABLE_BASIC_AUTH=true`). With the stack running:

```sh
bun run test:smoke   # from the repo root; reads the root .env
```
