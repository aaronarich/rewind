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
    playlist_scopes: boolean;
    display_name: string | null;
    last_synced_at: string | null;
    last_error: string | null;
}

export interface EndpointUrls {
    listenbrainz_base: string;
    mcp_endpoint: string;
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
    const minutes = Math.round(ms / 60_000);
    if (minutes < 60) {
        return `${minutes}m`;
    }
    return `${Math.round(ms / 3_600_000).toLocaleString()}h`;
}

export interface LibraryOwner {
    username: string;
    name: string;
}

export interface PlaySummary {
    plays: number;
    tracks: number;
    albums: number;
    listening_ms: number;
    duration_ms: number | null;
    artwork_url: string | null;
    first_played_at: string | null;
    last_played_at: string | null;
}

export interface TrackPlays {
    track_name: string;
    release_name: string | null;
    artwork_url: string | null;
    duration_ms: number | null;
    plays: number;
}

export interface YearPlays {
    year: string;
    plays: number;
}

export interface ArtistReport {
    summary: PlaySummary;
    tracks: TrackPlays[];
    albums: RankedAlbum[];
    years: YearPlays[];
    recent: ListenItem[];
}

export interface AlbumReport {
    summary: PlaySummary;
    tracks: TrackPlays[];
    years: YearPlays[];
    recent: ListenItem[];
}

export interface TrackReport {
    summary: PlaySummary;
    albums: RankedAlbum[];
    years: YearPlays[];
    recent: ListenItem[];
}

export function formatDate(iso: string | null): string {
    if (!iso) {
        return '—';
    }

    return new Date(iso).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
}

export function formatDateTime(iso: string): string {
    return new Date(iso).toLocaleString(undefined, {
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
    });
}

export function formatTime(iso: string): string {
    return new Date(iso).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
}

/** A listen's source as it is stored (`apple_music`), spaced for display; the tag itself is set in capitals. */
export function formatSource(source: string): string {
    return source.replaceAll('_', ' ');
}

/** A date with its weekday and no time, for rows that list one play each. */
export function formatDay(iso: string): string {
    return new Date(iso).toLocaleDateString(undefined, {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        year: 'numeric',
    });
}

export function formatPlays(plays: number): string {
    return `${plays.toLocaleString()} ${plays === 1 ? 'play' : 'plays'}`;
}
