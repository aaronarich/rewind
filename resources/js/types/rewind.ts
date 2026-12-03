export interface SharedUser {
    id: number;
    name: string;
    username: string;
    public_profile: boolean;
    email: string;
}

export interface ListenItem {
    id: number;
    artist_name: string;
    track_name: string;
    release_name: string | null;
    duration_ms: number | null;
    source: string;
    artwork_url: string | null;
    played_at: string;
}

export interface NowPlayingItem {
    artist_name: string;
    track_name: string;
    release_name: string | null;
    duration_ms: number | null;
    source: string;
    artwork_url: string | null;
    started_at: string;
    expires_at: string;
}

export interface RankedArtist {
    artist_name: string;
    plays: number;
}

export interface RankedTrack {
    artist_name: string;
    track_name: string;
    release_name: string | null;
    artwork_url: string | null;
    plays: number;
}

export interface RankedAlbum {
    artist_name: string;
    release_name: string;
    artwork_url: string | null;
    plays: number;
}

export interface ListeningStats {
    range: string;
    total_listens: number;
    unique_artists: number;
    unique_tracks: number;
    total_listening_ms: number;
    top_artists: RankedArtist[];
    top_tracks: RankedTrack[];
    top_albums: RankedAlbum[];
}

export interface ApiTokenSummary {
    id: number;
    name: string;
    token_prefix: string;
    last_used_at: string | null;
    created_at: string;
}

export interface SpotifyStatus {
    configured: boolean;
    connected: boolean;
    needs_reauth: boolean;
    display_name: string | null;
    last_synced_at: string | null;
    last_error: string | null;
}

export interface EndpointUrls {
    listenbrainz_base: string;
    public_recent: string;
    public_now_playing: string;
    public_stats: string;
}

export function formatRelativeTime(iso: string): string {
    const date = new Date(iso);
    const diffSeconds = Math.floor((Date.now() - date.getTime()) / 1000);

    if (diffSeconds < 60) {
        return 'just now';
    }
    const diffMinutes = Math.floor(diffSeconds / 60);
    if (diffMinutes < 60) {
        return `${diffMinutes}m ago`;
    }
    const diffHours = Math.floor(diffMinutes / 60);
    if (diffHours < 24) {
        return `${diffHours}h ago`;
    }
    const diffDays = Math.floor(diffHours / 24);
    if (diffDays < 30) {
        return `${diffDays}d ago`;
    }

    return date.toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' });
}

export function formatDurationMs(ms: number | null): string {
    if (!ms || ms <= 0) {
        return '--:--';
    }
    const totalSeconds = Math.floor(ms / 1000);
    const minutes = Math.floor(totalSeconds / 60);
    const seconds = totalSeconds % 60;

    return `${minutes}:${seconds.toString().padStart(2, '0')}`;
}

export function formatHours(ms: number): string {
    const hours = ms / 3_600_000;
    if (hours < 1) {
        const minutes = Math.round(ms / 60_000);
        return `${minutes}m`;
    }
    return `${hours.toFixed(1)}h`;
}
