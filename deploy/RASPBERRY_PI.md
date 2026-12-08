# Deploying Rewind on a Raspberry Pi ($0/mo)

This guide walks through deploying Rewind as a single compiled binary + SQLite database on a 64-bit Raspberry Pi (Pi 3/4/5 running 64-bit Raspberry Pi OS) behind a free **Cloudflare Tunnel**.

## 1. Build for Raspberry Pi

### Option A: Build directly on the Pi (easiest)
```sh
git clone https://github.com/<you>/rewind.git
cd rewind
npm ci
npm run build
cargo build --release
```
The compiled binary is at `target/release/rewind`.

### Option B: Cross-compile from your laptop/desktop (fastest)
Using [`cross`](https://github.com/cross-rs/cross) or `cargo-zigbuild`:
```sh
npm ci
npm run build
cargo zigbuild --release --target aarch64-unknown-linux-gnu
```
The compiled binary is at `target/aarch64-unknown-linux-gnu/release/rewind`.

## 2. Install on the Raspberry Pi

Install `sqlite3` (used by the backup script) and `rsync` (keeps asset upgrades clean without nesting directories):

```sh
sudo apt-get update && sudo apt-get install -y sqlite3 rsync
```

Create the service user and install the binary and assets (substitute `target/aarch64-unknown-linux-gnu/release/rewind` if cross-compiled):

```sh
sudo useradd --system --create-home --home-dir /opt/rewind --shell /usr/sbin/nologin rewind
sudo mkdir -p /opt/rewind/{database,deploy,public,resources/views,storage/app,storage/logs,storage/backups}

# Copy binary, built frontend assets, root views, backup script, and env template
sudo install -m 755 target/release/rewind /opt/rewind/rewind
sudo rsync -a --delete public/ /opt/rewind/public/
sudo rsync -a --delete resources/views/ /opt/rewind/resources/views/
sudo install -m 750 deploy/backup-sqlite.sh /opt/rewind/deploy/backup-sqlite.sh
sudo cp -n .env.example /opt/rewind/.env

sudo chown -R rewind:rewind /opt/rewind
sudo chmod 600 /opt/rewind/.env
```

Edit `/opt/rewind/.env`:
```ini
APP_NAME=Rewind
APP_ENV=production
APP_DEBUG=false
APP_URL=https://rewind.yourdomain.com
SERVER_PORT=8000

DB_CONNECTION=sqlite
DATABASE_URL=sqlite://database/database.sqlite?mode=rwc

# Keep public registration closed; create your personal account via CLI below
ALLOW_REGISTRATION=false
SESSION_ENCRYPT=true

# Optional: Spotify Web API credentials (https://developer.spotify.com/dashboard)
SPOTIFY_CLIENT_ID=
SPOTIFY_CLIENT_SECRET=
SPOTIFY_REDIRECT_URI="https://rewind.yourdomain.com/connections/spotify/callback"
```

Generate the app key, run migrations, and create your account from `/opt/rewind` (omitting `--password` prompts interactively without saving your password to shell history):
```sh
sudo -u rewind sh -c 'cd /opt/rewind && ./rewind key:generate && ./rewind migrate --force'
sudo -u rewind sh -c 'cd /opt/rewind && ./rewind rewind:create-user "Your Name" yourusername you@example.com'
```

## 3. Enable systemd Services

```sh
sudo cp deploy/systemd/rewind.service /etc/systemd/system/
sudo cp deploy/systemd/rewind-queue.service /etc/systemd/system/
sudo cp deploy/systemd/rewind-scheduler.service /etc/systemd/system/
sudo cp deploy/systemd/rewind-scheduler.timer /etc/systemd/system/

sudo systemctl daemon-reload
sudo systemctl enable --now rewind.service rewind-queue.service rewind-scheduler.timer
```

Check logs anytime with:
```sh
journalctl -u rewind -u rewind-queue -f
```

## 4. Expose Over HTTPS with a Free Cloudflare Tunnel

No port forwarding or dynamic DNS needed:

1. Install `cloudflared` on the Pi ([Cloudflare docs](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/)).
2. In **Cloudflare Zero Trust → Networks → Tunnels**, create a tunnel and point `rewind.yourdomain.com` → `http://localhost:8000`.
3. Rewind trusts local loopback proxies (`127.0.0.1`, `::1`) out of the box so `cloudflared`'s `X-Forwarded-For` header preserves real client IPs for rate limiting.
4. Optional: add a Cloudflare **Cache Rule** for `rewind.yourdomain.com/api/users/*` respecting origin `Cache-Control` headers (Rewind sets `public, max-age=30` and also caches stats server-side for 45 seconds).

## 5. Automated SQLite Backups

SD cards can fail—schedule a daily online backup (SQLite WAL mode is enabled automatically):

Add to the `rewind` user's crontab (`sudo crontab -u rewind -e`):
```cron
0 4 * * * /opt/rewind/deploy/backup-sqlite.sh /opt/rewind/database/database.sqlite /opt/rewind/storage/backups
```

Each backup is written with `0600` permissions, verified with `PRAGMA integrity_check`, and rotated after 14 days (`KEEP_DAYS`).

### Off-machine copy

Backups on the same SD card as the database do not survive the card. Set `RCLONE_REMOTE` and the script also uploads each backup with `rclone` and prunes the remote on the same schedule:

1. Create a private bucket (Cloudflare R2's free tier covers 10 GB of Standard storage) and an API token with **Object Read & Write** on that bucket only.
2. `sudo apt install rclone`, then run `rclone config` as the user whose crontab runs the backup: storage `s3`, provider `Cloudflare`, the token's access key ID and secret access key, and the endpoint `https://<account-id>.r2.cloudflarestorage.com`.
3. Name the remote and bucket in the crontab line:

```cron
0 4 * * * RCLONE_REMOTE="r2:rewind-backups" /opt/rewind/deploy/backup-sqlite.sh /opt/rewind/database/database.sqlite /opt/rewind/storage/backups
```

The bucket keeps backups for `KEEP_DAYS` too; set `REMOTE_KEEP_DAYS` (e.g. `REMOTE_KEEP_DAYS=7`) to keep fewer there. A failed upload fails the script, and the next run uploads whatever the bucket is missing. To restore, `rclone copy r2:rewind-backups/<file> .`, `gunzip` it and put it in place of `database/database.sqlite` with the services stopped.
