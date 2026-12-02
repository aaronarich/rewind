# Rewind

A self-hosted personal music scrobbler and listening history API built with **[Laravel Rust](https://laravel.com/rust)** and **SQLite**, designed to run cleanly as a single binary on a Raspberry Pi (or any small Linux box).

Rewind gives you full ownership of your listening history without relying on Last.fm—capturing plays from streaming services and exposing a clean JSON API for your personal website.

## Planned Architecture

- **Framework:** Laravel Rust (Axum + Tokio + typed ORM/migrations + Inertia/React/Tailwind)
- **Database:** SQLite (single file, zero external DB server required)
- **Ingestion:**
  - **ListenBrainz-compatible API** (`GET /1/validate-token`, `POST /1/submit-listens`) — works out of the box with Web Scrobbler, Pano Scrobbler, Multi-Scrobbler, Navidrome, and other scrobblers that support a custom ListenBrainz server URL.
  - **Scheduled Spotify Poller** — background job polling Spotify's `/v1/me/player/recently-played` endpoint with automatic OAuth token refresh and deduplication.
- **Public Website API:** Read-only, CORS-enabled JSON endpoints (`/api/users/{username}/recent`, `/now-playing`, `/stats`) to pull your listening history into your personal website.
- **Dashboard:** Authenticated Inertia + React UI for browsing recent plays, viewing top charts, managing API tokens, and connecting Spotify.
- **Hosting:** Single compiled binary + SQLite on a Raspberry Pi, exposed over HTTPS via a free Cloudflare Tunnel (`cloudflared`).

## Prerequisites

- **Rust** `1.99+` (`rustup` / `cargo`)
- **Node.js** `22.18+` (for the Inertia + React + Tailwind frontend)

## Local Development

1. Copy the environment file and generate an application key:

   ```sh
   cp .env.example .env
   cargo run -- key:generate
   ```

2. Run database migrations (creates `database/database.sqlite` automatically):

   ```sh
   cargo run -- migrate
   ```

3. Install frontend dependencies and start the dev servers (Rust server, queue worker, and Vite):

   ```sh
   npm install
   npm run dev
   ```

   The app will be available at `http://localhost:8000`.

## Useful Commands

```sh
cargo test                  # Run Rust feature & unit tests
cargo clippy --all-targets  # Lint Rust code
cargo fmt                   # Format Rust code
npm run types:check         # TypeScript typecheck
npm run check               # Frontend lint & format check
npm run build               # Build production frontend assets
```

## Raspberry Pi Deployment (Overview)

Rewind compiles into a single native binary (`target/release/rewind`) with migrations embedded:

1. Build production frontend assets (`npm run build`) and compile the release binary for your Pi's architecture (`aarch64-unknown-linux-gnu` for 64-bit Raspberry Pi OS).
2. Copy the `rewind` binary along with `public/`, `resources/views/`, and `.env` to the Pi.
3. Run migrations (`./rewind migrate --force`) and manage the web server, queue worker (`./rewind queue:work`), and scheduler (`./rewind schedule:run`) with `systemd`.
4. Point a free Cloudflare Tunnel (`cloudflared`) at the local port for HTTPS without opening home router ports.

## License

MIT
