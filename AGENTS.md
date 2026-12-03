# Rewind — Laravel for Rust Application

Rewind is a self-hosted personal music scrobbler and listening history API built with **Laravel for Rust**, **SQLite (WAL mode)**, and an **Inertia + React + TypeScript + Tailwind v4** frontend, designed to run as a single binary on a Raspberry Pi behind a Cloudflare Tunnel at \$0/month.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, trusted loopback proxies, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `listenbrainz.rs`, `channels.rs`).
- `src/http/guards.rs` — Stateless `ApiTokens` `RequestGuard` (`Authorization: Token|Bearer <token>`, SHA-256 hashed).
- `src/http/handlers/` — Request handlers organized by resource (`dashboard`, `history`, `listens`, `settings`, `api_tokens`, `profile_visibility`, `spotify_connections`, `listenbrainz`, `public_api`, `profiles`, `artists`, `albums`, `tracks`, `auth`, `welcome`).
- `src/http/middleware/` — Application middleware (`HandleInertiaRequests`, `force_json`, `cache_immutable_assets`).
- `src/models/` — Database models, policies, and factories (`User`, `ApiToken`, `Listen`, `NowPlaying`, `SpotifyConnection`, `Artwork`, `TrackLengthLookup`).
- `src/actions/` — Reusable domain actions (`stats.rs`, `library.rs`, `sync_spotify.rs`, `artwork.rs`, `track_lengths.rs`).
- `src/services/` — External integrations (`spotify.rs`, `cover_art.rs`, `track_lengths.rs`).
- `src/jobs/` — Queued jobs (`SyncSpotifyConnection`, `BackfillArtwork`, `BackfillTrackLengths`).
- `src/config/` — Application configuration (`database.rs` with SQLite default + WAL PRAGMAs, `services.rs`, `cors.rs`).
- `src/console/` — Console commands (`rewind:create-user`, `rewind:import-lastfm`, `rewind:import-spotify`, `rewind:sync-spotify`, `rewind:backfill-artwork`, `rewind:backfill-track-lengths`, `rewind:set-avatar`) and the scheduler (Spotify playback poll every 10 seconds, artwork backfill daily at 07:00 UTC, track length backfill at 08:00 UTC).
- `database/migrations/` — Forward-only SQL migrations.
- `resources/js/` — Inertia React pages (`pages/`), `layouts/AppLayout.tsx`, shared components (`components/BrandMark.tsx`, `SectionBand.tsx`, `ListeningReport.tsx`, `ListenList.tsx`, `AlbumTile.tsx`, `MusicLinks.tsx`, `LibraryParts.tsx`, `TrackArtwork.tsx`, `DitheredImage.tsx`, `ArtworkLightbox.tsx`, `ThemeToggle.tsx`), and types (`types/rewind.ts`).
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
  - `rewind:backfill-track-lengths [--limit N] [--retry-missing] [-v]`
  - `rewind:set-avatar <username> <path>`
- Lint Rust: `cargo clippy --all-targets -- -D warnings`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npx vp check --fix` (the linter crashes with SIGILL on the Pi; use `npx vp fmt resources/js` there)
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)
- Deploy on the Pi: `./deploy/deploy.sh` (release build, frontend build, migrate, restart `rewind.service` and `rewind-queue.service`). The frontend build deletes the hashed assets the running server points at, so never run `npm run build` on the Pi without restarting straight after.
- Build speed on the Pi: release builds are incremental (`[profile.release]` in `Cargo.toml`), so a small change rebuilds in under a minute instead of four. Changing the linker, `rustflags` or a profile recompiles every dependency (10–25 minutes), so don't do it casually. Run one cargo command at a time.
- Logs on the Pi: services run as **user** units, but Raspberry Pi OS keeps journald volatile, so `journalctl --user -u <unit>` finds nothing. Use `journalctl --user-unit <unit> -f` (e.g. `rewind`, `rewind-queue`, `rewind-backfill`). `resources/views/app.html` is read at startup, so changes to it need a `rewind.service` restart.

## Rewind Architecture & Guardrails

- **Database & SQLite WAL:** Default connection is SQLite with `journal_mode=WAL`, `busy_timeout=5000`, `synchronous=NORMAL`, and `foreign_keys=ON` initialized per connection in `src/config/database.rs`. Use `db::transaction_with_attempts(3, ...)` for read-then-write transactions so WAL `SQLITE_BUSY` retries cleanly. Never edit already-deployed migrations in place—always add new forward-only migrations.
- **Deduplication (`Listen::record`):** Exact duplicates use the unique key `(user_id, played_at, artist_name, track_name)`. Fuzzy deduplication applies **only across different sources** (`source != incoming`), matching by `isrc`, `external_id`, or Unicode `.to_lowercase()` artist+track within `max(incoming_duration, candidate_duration) + 60s` slack so legitimate same-source repeats are never dropped.
- **Bulk Archive Imports:** Historical importers (`rewind:import-lastfm`, `rewind:import-spotify`) leave `raw_payload` as `NULL` to keep the SQLite file compact for 200k+ scrobble libraries, and `rewind:import-lastfm` uses batched multi-row `INSERT ... ON CONFLICT DO NOTHING`.
- **Album Artwork (`rewind:backfill-artwork`, `BackfillArtwork`):** Cover art is cached locally on the `public` disk (`storage/app/public/artwork/<key[..2]>/<key>.<ext>`, served at `/storage/artwork/...`) and its URL written to `listens.artwork_url`; listens that already have an `artwork_url` (e.g. from Spotify sync) are never overwritten. Lookups go most-played first through `CoverArtFinder`: Cover Art Archive (via a MusicBrainz release-group search) → iTunes → Spotify catalog search (only when `SPOTIFY_CLIENT_ID`/`SECRET` are set; app-only client-credentials token). Every candidate must match artist **and** title (`closest_match`), so a wrong cover is worse than none. The `artworks` table records hits and misses per `release_key` (`Artwork::key_for`: SHA-256 of trimmed, lowercased artist + release); misses are rechecked after 30 days or with `--retry-missing`. A failed lookup (`LookupError`) is **not** recorded, so a later run retries it, and a run aborts after 5 consecutive failures. A Spotify 429 is not a failure and is never retried: `SpotifyCatalog` stays away for as long as the `Retry-After` header says (lockouts last hours; 15 minutes without the header), remembered in the `spotify-catalog-rate-limited` cache key so every run and nightly job honours it, and the run carries on with the other sources, leaving releases only Spotify could still answer unrecorded (`Lookup::Skipped`, and `TrackLengths::spotify_skipped` for track lengths, which still keeps what MusicBrainz knew). Respect the per-source throttles (MusicBrainz 1/s, iTunes ~20/min, Spotify one request per 5 s and at most `SPOTIFY_CATALOG_DAILY_LIMIT` catalogue requests per UTC day, default 600; Spotify publishes no numbers, so these are cautious guesses) and send the `COVER_ART_CONTACT` User-Agent; tests disable throttling with `COVER_ART_THROTTLE=false`. A cache lock (`artwork-backfill`) keeps the manual command and the nightly job (200 lookups max) from overlapping.
- **Track Lengths (`rewind:backfill-track-lengths`, `BackfillTrackLengths`):** Last.fm exports carry no track lengths, so listening time only counts listens whose `duration_ms` is set. The backfill fills `listens.duration_ms` where it is `NULL` and never overwrites one. It first copies lengths between a user's listens to the same artist + track, then looks up each release with length-less listens, most played first: one MusicBrainz recording search (`artist:"…" AND release:"…"`, `limit=100`) returns the whole track list, and Spotify (album search → `/albums/{id}/tracks`) is asked only when tracks are still unmatched. Titles match exactly first, then with qualifiers like "(Remastered)" ignored. `track_length_lookups` records each checked release by `Artwork::key_for`; releases that still have length-less listens are rechecked after 30 days or with `--retry-missing`. It shares the `artwork-backfill` lock and the MusicBrainz/Spotify throttles with the artwork backfill, so the two never run at once.
- **Public Profiles (`/user/{username}`):** `profiles::show` renders the `Profile` page for users with `public_profile = true` (`User::find_public`; private and unknown usernames both 404). It shares `ListeningReport` with the dashboard, so chart changes apply to both. Avatars are set with `rewind:set-avatar` and stored on the `public` disk as `avatars/<username>-<content hash>.<ext>`. The homepage JSON preview shows a random listen from a public profile (`welcome::random_public_track`).
- **Library Pages (`/user/{username}/artist|album|track`):** `artists::show`, `albums::show` and `tracks::show` render one user's plays of an artist, album or track from `src/actions/library.rs` (totals, plays by year, ranked tracks, albums, recent listens). Names travel in the query string (`?name=`, `?artist=&name=`), never the path, because names like "AC/DC" contain slashes; build links with the helpers in `MusicLinks.tsx`. `User::find_visible_to` shows a public profile to anyone and a private one only to its owner; everything else is a 404, as is music the user never played. Names match exactly. Each query names its index with `INDEXED BY`, because SQLite otherwise walks the whole `played_at` index for an artist last played years ago.
- **History Filters (`/history`):** `year`, `month` and `day` narrow the archive to that period (a month needs its year, a day its month; a date that does not exist is ignored and `period` comes back `null`). The page sends the browser's IANA zone as `tz` so a day starts at the viewer's midnight.
- **Stats Performance (`src/actions/stats.rs`):** Pages use `compute_stats_cached` (45s). All-time charts rank from the covering indexes `(user_id, artist_name, track_name)` and `(user_id, artist_name, release_name)` and only then look up artwork for the winners; ranged charts group with a unary `+` (`GROUP BY +artist_name`) so SQLite stays on the `played_at` range index. Check `EXPLAIN QUERY PLAN` on a copy of the production database before changing these queries.
- **Static Caching:** `cache_immutable_assets` marks `/build/assets/`, `/storage/artwork/` and `/storage/avatars/` as `immutable` for a year, so a file at those paths must never change in place—give it a new name instead.
- **Spotify Sync (`src/actions/sync_spotify.rs`):** Spotify has no push API, so `poll_spotify_connections` runs every 10 seconds as a scheduler callback (`console::poll_spotify`). Each tick makes one `currently-playing` request per connection and fetches `recently-played` only when the track changes, playback stops, or 2 minutes have passed—Spotify adds a track to recently-played as it finishes, so a track change is the moment to record it. Listens always come from `recently-played`, never from what the poll observed, so they keep Spotify's own `played_at`. An unchanged track writes nothing to the database. A 429 pauses all polling for 2 minutes through the `spotify-rate-limited` cache key. `rewind-scheduler.timer` needs `AccuracySec=1s`, because sub-minute tasks repeat only for the remainder of the minute `schedule:run` started in. Dashboard and profile pages refresh their live props every 5 seconds with `usePoll` in `ListeningReport`, and at once when the tab becomes visible again.
- **Security & Auth:** Public registration defaults to closed (`ALLOW_REGISTRATION=false`). API tokens store only SHA-256 hashes and are shown once via encrypted session flash. Spotify OAuth tokens are encrypted at rest with `Encrypted<String>`. `invalid_grant` sets `needs_reauth = true`; `invalid_client` must not disable user connections. Public `/api/users/{username}/*` endpoints enforce `public_profile = true` and return `404` for both private and unknown usernames.
- **UI Design System:**
  - **Palette:** Light and dark themes share one set of tokens in `resources/css/app.css`: `paper` (background), `ink` (text), `rule` (borders), `surface`, `brand` (`#2732FF` cobalt fills, same in both themes, always with literal `text-white`) and `accent` (cobalt text, borders and outlines; lightened to `#7A84FF` in dark for contrast). Never use `bg-white`, `text-black` or `border-black` for chrome. `html.dark` switches the theme; `ThemeToggle` stores the choice in `localStorage.theme` and an inline script in `app.html` applies it before paint (default: system preference). No soft pastel gradients.
  - **Images:** Covers and avatars render through `DitheredImage` (4×4 Bayer colour dither on a canvas, Game Boy Camera style). Album tiles and the avatar dissolve to the original on hover or press; `TrackArtwork` thumbnails stay dithered and pop the original out beside the cursor instead. No zoom effects. Every cover is also a button that opens `ArtworkLightbox` (the original, large), which closes on a tap anywhere, a swipe, Escape or its Close button.
  - **Small screens:** `SectionBand` hides its gutter label below `md` (it would repeat the heading under it) and names the section with `aria-label` instead. The signed-in header puts the three tabs on their own full-width row, footer cells share the width equally, and tap targets are at least 44px tall. A grid or flex child holding a `<pre>` needs `min-w-0`, or it widens the whole page.
  - **Geometry:** Sharp **90° right angles** everywhere—no rounded corners or drop shadows. Use 1px `border-rule` full-bleed architectural grid dividers, `SectionBand` with rotated vertical left gutter labels, and full-height (`min-h-screen` + `grow`) bands extending seamlessly to the footer.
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
