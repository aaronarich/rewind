# Rewind

A self-hosted personal music scrobbler and listening history API built with **[Laravel Rust](https://laravel.com/rust)** and **SQLite**, designed to run as a single binary on a Raspberry Pi behind a free Cloudflare Tunnel.

Rewind gives you full ownership of your listening history without relying on Last.fm—capturing plays from Spotify and ListenBrainz-compatible scrobblers, and exposing a clean JSON API for your personal website.

## Features (V1)

- **Account & Dashboard (Inertia + React + Tailwind):** Sign up / sign in (with `ALLOW_REGISTRATION=false` lock option after creating your personal account), live Now Playing banner, time-range stats (`7d`, `30d`, `90d`, `all`), top artists & tracks, searchable listening history, and scrobble deletion.
- **ListenBrainz-Compatible Ingestion API:**
  - `GET /1/validate-token` (supports `Authorization: Token <token>` and `?token=...`)
  - `POST /1/submit-listens` (supports `single`, `import`, and `playing_now`, with `Token` or `Bearer` auth and automatic deduplication)
  - Works out of the box with **Web Scrobbler**, **Pano Scrobbler**, **Multi-Scrobbler**, **Navidrome**, and any other client supporting a custom ListenBrainz server URL.
- **Spotify OAuth & Scheduled Polling:**
  - Encrypted OAuth access & refresh tokens stored locally with AES-256 (`Encrypted<String>`).
  - Near-real-time sync: now playing is polled every 10 seconds and plays are recorded as each track finishes, with automatic token refresh, cursor tracking, deduplication, and currently-playing updates.
  - Manual "Sync now" button in Settings and `rewind:sync-spotify` CLI command.
- **Historical Import CLIs:**
  - `rewind:import-lastfm <username> <path>` bulk-imports Last.fm CSV or JSON archives (optimized for 200k+ scrobble histories using batched `ON CONFLICT DO NOTHING` inserts).
  - `rewind:import-spotify <username> <path>` imports Spotify Extended Streaming History JSON exports.
- **Album Artwork:**
  - `rewind:backfill-artwork` finds cover art for listens that have none (Cover Art Archive first, then iTunes), caches the images on the `public` disk under `/storage/artwork`, and is safe to stop and re-run.
  - A nightly job keeps newly scrobbled albums filled in and retries albums with no artwork after 30 days.
- **Library Transfer (`/library`):** moves saved songs, albums, artists and playlists between Spotify and Apple Music, in either direction.
  - Spotify to Apple Music: take a snapshot on the web, then add it from the iPhone app (Settings, Copy Spotify Library).
  - Apple Music to Spotify: send the library from the iPhone app (Settings, Send Apple Music Library), then find and add it on the web.
  - Needs the queue worker, a Spotify connection with library permissions (reconnect once if you linked Spotify earlier), an API token in the [iPhone app](https://github.com/aaronarich/rewind-ios), and Sync Library turned on in Apple Music.
- **Public Personal Website JSON API (CORS-enabled, `Cache-Control: public, max-age=30`):**
  - `GET /api/users/{username}/now-playing`
  - `GET /api/users/{username}/recent?limit=20&page=1`
  - `GET /api/users/{username}/stats?range=30d&limit=10`
- **Raspberry Pi Deployment Kit:** `systemd` unit files, WAL-safe online SQLite backup script, and Cloudflare Tunnel guide in [`deploy/RASPBERRY_PI.md`](deploy/RASPBERRY_PI.md).

## Prerequisites

- **Rust** `1.99+` (`rustup` / `cargo`)
- **Node.js** `22.18+` (for the Inertia + React + Tailwind frontend)

## Local Development

1. Copy the environment file and generate an application key:

   ```sh
   cp .env.example .env
   cargo run -- key:generate
   ```

2. Run database migrations (creates `database/database.sqlite` automatically with WAL mode enabled) and create your account:

   ```sh
   cargo run -- migrate
   cargo run -- rewind:create-user "Your Name" yourusername you@example.com
   ```

3. Install frontend dependencies and start the dev servers (Rust server, queue worker, and Vite):

   ```sh
   npm install
   npm run dev
   ```

   Open `http://localhost:8000` and sign in (or set `ALLOW_REGISTRATION=true` in `.env` if you want open sign-ups).

## Useful Commands

```sh
cargo test                                         # Run Rust test suite
cargo clippy --all-targets                         # Lint Rust code
cargo fmt                                          # Format Rust code
cargo run -- rewind:create-user <name> <user> <email>  # Create a user via CLI
cargo run -- rewind:sync-spotify                   # Trigger Spotify sync from CLI
cargo run -- rewind:import-lastfm <user> <file>    # Bulk-import Last.fm CSV/JSON archive
cargo run -- rewind:import-spotify <user> <file>   # Import Spotify Extended History JSON
cargo run -- rewind:backfill-artwork               # Find & cache album artwork (--limit N, --retry-missing)
cargo run -- rewind:backfill-track-lengths         # Look up track lengths so listening time counts imports
npm run types:check                                # TypeScript typecheck
npm run check                                      # Frontend lint & format check
npm run build                                      # Build production frontend assets
```

## Raspberry Pi Deployment

See [`deploy/RASPBERRY_PI.md`](deploy/RASPBERRY_PI.md) for full instructions on compiling for `aarch64`, installing the `systemd` services (`rewind`, `rewind-queue`, `rewind-scheduler.timer`), setting up daily SQLite backups, and exposing HTTPS via a free Cloudflare Tunnel.

## License

MIT
