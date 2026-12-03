# Rewind — Laravel for Rust Application

Rewind is a self-hosted personal music scrobbler and listening history API built with **Laravel for Rust**, **SQLite (WAL mode)**, and an **Inertia + React + TypeScript + Tailwind v4** frontend, designed to run as a single binary on a Raspberry Pi behind a Cloudflare Tunnel at \$0/month.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, trusted loopback proxies, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `listenbrainz.rs`, `channels.rs`).
- `src/http/guards.rs` — Stateless `ApiTokens` `RequestGuard` (`Authorization: Token|Bearer <token>`, SHA-256 hashed).
- `src/http/handlers/` — Request handlers organized by resource (`dashboard`, `history`, `listens`, `settings`, `api_tokens`, `profile_visibility`, `spotify_connections`, `listenbrainz`, `public_api`, `auth`, `welcome`).
- `src/http/middleware/` — Application middleware (`HandleInertiaRequests`, `force_json`).
- `src/models/` — Database models, policies, and factories (`User`, `ApiToken`, `Listen`, `NowPlaying`, `SpotifyConnection`, `Artwork`).
- `src/actions/` — Reusable domain actions (`stats.rs`, `sync_spotify.rs`, `artwork.rs`).
- `src/services/` — External integrations (`spotify.rs`, `cover_art.rs`).
- `src/jobs/` — Queued jobs (`SyncSpotifyConnection`, `SyncAllSpotifyConnections`, `BackfillArtwork`).
- `src/config/` — Application configuration (`database.rs` with SQLite default + WAL PRAGMAs, `services.rs`, `cors.rs`).
- `src/console/` — Console commands (`rewind:create-user`, `rewind:import-lastfm`, `rewind:import-spotify`, `rewind:sync-spotify`, `rewind:backfill-artwork`) and the scheduler (Spotify sync every 15 minutes, artwork backfill daily at 07:00 UTC).
- `database/migrations/` — Forward-only SQL migrations.
- `resources/js/` — Inertia React pages (`pages/`), `layouts/AppLayout.tsx`, shared components (`components/BrandMark.tsx`, `SectionBand.tsx`, `TrackArtwork.tsx`), and types (`types/rewind.ts`).
- `deploy/` — Raspberry Pi deployment guide (`RASPBERRY_PI.md`), `systemd` units, and WAL-safe online SQLite backup script (`backup-sqlite.sh`).
- `tests/` — Feature and unit/integration tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test listenbrainz`)
- Run app commands: `laravel <command>` or `cargo run -- <command>`:
  - `rewind:create-user <name> <username> <email> [--private]`
  - `rewind:import-lastfm <username> <path> [--cross-source-dedup]`
  - `rewind:import-spotify <username> <path> [--min-ms 30000]`
  - `rewind:sync-spotify`
  - `rewind:backfill-artwork [--limit N] [--retry-missing] [-v]`
- Lint Rust: `cargo clippy --all-targets -- -D warnings`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npx vp check --fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)
- Logs on the Pi: services run as **user** units, but Raspberry Pi OS keeps journald volatile, so `journalctl --user -u <unit>` finds nothing. Use `journalctl --user-unit <unit> -f` (e.g. `rewind`, `rewind-queue`, `rewind-artwork`). `resources/views/app.html` is read at startup, so changes to it need a `rewind.service` restart.

## Rewind Architecture & Guardrails

- **Database & SQLite WAL:** Default connection is SQLite with `journal_mode=WAL`, `busy_timeout=5000`, `synchronous=NORMAL`, and `foreign_keys=ON` initialized per connection in `src/config/database.rs`. Use `db::transaction_with_attempts(3, ...)` for read-then-write transactions so WAL `SQLITE_BUSY` retries cleanly. Never edit already-deployed migrations in place—always add new forward-only migrations.
- **Deduplication (`Listen::record`):** Exact duplicates use the unique key `(user_id, played_at, artist_name, track_name)`. Fuzzy deduplication applies **only across different sources** (`source != incoming`), matching by `isrc`, `external_id`, or Unicode `.to_lowercase()` artist+track within `max(incoming_duration, candidate_duration) + 60s` slack so legitimate same-source repeats are never dropped.
- **Bulk Archive Imports:** Historical importers (`rewind:import-lastfm`, `rewind:import-spotify`) leave `raw_payload` as `NULL` to keep the SQLite file compact for 200k+ scrobble libraries, and `rewind:import-lastfm` uses batched multi-row `INSERT ... ON CONFLICT DO NOTHING`.
- **Album Artwork (`rewind:backfill-artwork`, `BackfillArtwork`):** Cover art is cached locally on the `public` disk (`storage/app/public/artwork/<key[..2]>/<key>.<ext>`, served at `/storage/artwork/...`) and its URL written to `listens.artwork_url`; listens that already have an `artwork_url` (e.g. from Spotify sync) are never overwritten. Lookups go most-played first through `CoverArtFinder`: Cover Art Archive (via a MusicBrainz release-group search) → iTunes → Spotify catalog search (only when `SPOTIFY_CLIENT_ID`/`SECRET` are set; app-only client-credentials token). Every candidate must match artist **and** title (`closest_match`), so a wrong cover is worse than none. The `artworks` table records hits and misses per `release_key` (`Artwork::key_for`: SHA-256 of trimmed, lowercased artist + release); misses are rechecked after 30 days or with `--retry-missing`. A failed lookup (`LookupError`) is **not** recorded, so a later run retries it, and a run aborts after 5 consecutive failures. Respect the per-source throttles (MusicBrainz 1/s, iTunes ~20/min, Spotify 1/s) and send the `COVER_ART_CONTACT` User-Agent; tests disable throttling with `COVER_ART_THROTTLE=false`. A cache lock (`artwork-backfill`) keeps the manual command and the nightly job (200 lookups max) from overlapping.
- **Security & Auth:** Public registration defaults to closed (`ALLOW_REGISTRATION=false`). API tokens store only SHA-256 hashes and are shown once via encrypted session flash. Spotify OAuth tokens are encrypted at rest with `Encrypted<String>`. `invalid_grant` sets `needs_reauth = true`; `invalid_client` must not disable user connections. Public `/api/users/{username}/*` endpoints enforce `public_profile = true` and return `404` for both private and unknown usernames.
- **UI Design System:**
  - **Palette:** Pure white background (`#FFFFFF`), solid black text & rules (`#000000`), and `#2732FF` cobalt accents (`--color-brand` in `resources/css/app.css`). No dark-mode chrome or soft pastel gradients.
  - **Geometry:** Sharp **90° right angles** everywhere—no rounded corners or drop shadows. Use `1px solid #000` full-bleed architectural grid dividers, `SectionBand` with rotated vertical left gutter labels, and full-height (`min-h-screen` + `grow`) bands extending seamlessly to the footer.
  - **Favicon:** `public/favicon.svg` (⏪ emoji) and `public/favicon.ico` (rendered fallback), linked from `resources/views/app.html` with a `?v=N` query. Bump `N` when changing either icon, because Cloudflare caches them.
  - **Typography:** **Space Grotesk** for UI & headings paired with **Space Mono** for numbers (`tabular-nums`), timestamps, source tags, and API paths.

## General Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Keep a model's factory and policy in the same file as the model.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection. Use comments sparingly—only for a non-obvious *why*.
- Tests read `.env`, so `src/testing.rs` blanks real third-party credentials (e.g. Spotify) to keep them hermetic; tests that need them set their own with `.with_envs(...)`.
- Verify changes with real `#[laravel::test]` feature/integration tests using subsystem fakes (`client::fake`, `queue::fake`, `app.travel(...)`). Always use `laravel::now()` rather than `SystemTime::now()`.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
