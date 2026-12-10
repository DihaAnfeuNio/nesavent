import { getCookieValue } from '@/lib/format';

export type ReverbConnectionStatus = 'disabled' | 'connecting' | 'connected' | 'disconnected';

interface PusherFrame {
    event?: string;
    channel?: string;
    data?: unknown;
}

interface ChannelSubscription {
    channelName: string;
    isPrivate: boolean;
    subscribed: boolean;
    subscribing: boolean;
    listeners: Map<string, Set<(payload: unknown) => void>>;
}

interface ReverbConfig {
    appKey: string;
    wsUrl: string;
}

function readReverbConfig(): ReverbConfig | null {
    if (typeof window === 'undefined' || typeof WebSocket === 'undefined') {
        return null;
    }

    const appKey = String(import.meta.env.VITE_REVERB_APP_KEY ?? '').trim();
    if (!appKey) {
        return null;
    }

    const host = String(import.meta.env.VITE_REVERB_HOST ?? '').trim() || window.location.hostname || 'localhost';
    const fallbackScheme = window.location.protocol === 'https:' ? 'https' : 'http';
    const scheme = (String(import.meta.env.VITE_REVERB_SCHEME ?? '').trim() || fallbackScheme).toLowerCase();
    const rawPort = String(import.meta.env.VITE_REVERB_PORT ?? '').trim();
    const port = rawPort || (scheme === 'https' || scheme === 'wss' ? '443' : '8080');
    const wsScheme = scheme === 'https' || scheme === 'wss' ? 'wss' : 'ws';

    const wsUrl = `${wsScheme}://${host}:${port}/app/${encodeURIComponent(appKey)}?protocol=7&client=nesavent-reverb&version=1.0&flash=false`;
    return { appKey, wsUrl };
}

export function isReverbConfigured(): boolean {
    return readReverbConfig() !== null;
}

class ReverbSocketManager {
    private socket: WebSocket | null = null;
    private socketId: string | null = null;
    private status: ReverbConnectionStatus = 'disconnected';
    private channels = new Map<string, ChannelSubscription>();
    private statusListeners = new Set<(status: ReverbConnectionStatus) => void>();
    private reconnectTimer: number | null = null;
    private reconnectAttempt = 0;

    private setStatus(next: ReverbConnectionStatus): void {
        if (this.status === next) return;
        this.status = next;
        for (const listener of this.statusListeners) {
            listener(next);
        }
    }

    public onStatusChange(listener: (status: ReverbConnectionStatus) => void): () => void {
        const config = readReverbConfig();
        if (!config) {
            listener('disabled');
            return () => {};
        }
        this.statusListeners.add(listener);
        listener(this.status);
        return () => {
            this.statusListeners.delete(listener);
        };
    }

    public subscribe<T>(
        rawChannel: string,
        isPrivate: boolean,
        eventName: string,
        callback: (payload: T) => void,
    ): () => void {
        const config = readReverbConfig();
        if (!config) {
            return () => {};
        }

        const channelName = isPrivate && !rawChannel.startsWith('private-') ? `private-${rawChannel}` : rawChannel;

        let sub = this.channels.get(channelName);
        if (!sub) {
            sub = {
                channelName,
                isPrivate,
                subscribed: false,
                subscribing: false,
                listeners: new Map(),
            };
            this.channels.set(channelName, sub);
        }

        let eventListeners = sub.listeners.get(eventName);
        if (!eventListeners) {
            eventListeners = new Set();
            sub.listeners.set(eventName, eventListeners);
        }
        const wrapped = callback as (payload: unknown) => void;
        eventListeners.add(wrapped);

        this.ensureConnected(config);
        if (this.socketId && !sub.subscribed && !sub.subscribing) {
            void this.sendSubscribe(sub);
        }

        return () => {
            const current = this.channels.get(channelName);
            if (!current) return;
            const set = current.listeners.get(eventName);
            if (set) {
                set.delete(wrapped);
                if (set.size === 0) {
                    current.listeners.delete(eventName);
                }
            }
            if (current.listeners.size === 0) {
                this.channels.delete(channelName);
                if (this.socket && this.socket.readyState === WebSocket.OPEN && current.subscribed) {
                    this.sendFrame({
                        event: 'pusher:unsubscribe',
                        data: { channel: channelName },
                    });
                }
            }
            if (this.channels.size === 0) {
                this.teardown();
            }
        };
    }

    private ensureConnected(config: ReverbConfig): void {
        if (
            this.socket &&
            (this.socket.readyState === WebSocket.OPEN || this.socket.readyState === WebSocket.CONNECTING)
        ) {
            return;
        }
        if (this.reconnectTimer !== null) {
            window.clearTimeout(this.reconnectTimer);
            this.reconnectTimer = null;
        }

        this.setStatus('connecting');
        try {
            const ws = new WebSocket(config.wsUrl);
            this.socket = ws;

            ws.addEventListener('message', (event) => {
                if (this.socket !== ws || typeof event.data !== 'string') return;
                this.handleMessage(event.data);
            });

            ws.addEventListener('close', () => {
                if (this.socket !== ws) return;
                this.socket = null;
                this.socketId = null;
                for (const sub of this.channels.values()) {
                    sub.subscribed = false;
                    sub.subscribing = false;
                }
                this.setStatus('disconnected');
                this.scheduleReconnect();
            });

            ws.addEventListener('error', () => {
                // Close event handles cleanup and backoff reconnect silently.
            });
        } catch {
            this.socket = null;
            this.setStatus('disconnected');
            this.scheduleReconnect();
        }
    }

    private scheduleReconnect(): void {
        if (this.channels.size === 0 || typeof window === 'undefined') return;
        if (typeof navigator !== 'undefined' && navigator.onLine === false) return;
        if (this.reconnectTimer !== null) return;

        const delayMs = Math.min(30_000, 1500 * 2 ** Math.min(this.reconnectAttempt, 4));
        this.reconnectAttempt += 1;
        this.reconnectTimer = window.setTimeout(() => {
            this.reconnectTimer = null;
            const config = readReverbConfig();
            if (config && this.channels.size > 0) {
                this.ensureConnected(config);
            }
        }, delayMs);
    }

    private teardown(): void {
        if (this.reconnectTimer !== null) {
            window.clearTimeout(this.reconnectTimer);
            this.reconnectTimer = null;
        }
        this.reconnectAttempt = 0;
        this.socketId = null;
        if (this.socket) {
            const ws = this.socket;
            this.socket = null;
            try {
                ws.close();
            } catch {
                // Ignore WebSocket close errors during teardown.
            }
        }
        this.setStatus('disconnected');
    }

    private sendFrame(frame: Record<string, unknown>): void {
        if (!this.socket || this.socket.readyState !== WebSocket.OPEN) return;
        this.socket.send(JSON.stringify(frame));
    }

    private parseData(raw: unknown): unknown {
        if (typeof raw !== 'string') return raw;
        try {
            return JSON.parse(raw);
        } catch {
            return raw;
        }
    }

    private handleMessage(rawText: string): void {
        let frame: PusherFrame;
        try {
            frame = JSON.parse(rawText) as PusherFrame;
        } catch {
            return;
        }

        const eventName = frame.event;
        if (!eventName) return;

        if (eventName === 'pusher:ping') {
            this.sendFrame({ event: 'pusher:pong', data: {} });
            return;
        }

        if (eventName === 'pusher:connection_established') {
            const data = this.parseData(frame.data) as { socket_id?: string } | null;
            if (data?.socket_id) {
                this.socketId = data.socket_id;
                this.reconnectAttempt = 0;
                this.setStatus('connected');
                for (const sub of this.channels.values()) {
                    if (!sub.subscribed && !sub.subscribing) {
                        void this.sendSubscribe(sub);
                    }
                }
            }
            return;
        }

        if (eventName === 'pusher_internal:subscription_succeeded' && frame.channel) {
            const sub = this.channels.get(frame.channel);
            if (sub) {
                sub.subscribed = true;
                sub.subscribing = false;
            }
            return;
        }

        if (frame.channel) {
            const sub = this.channels.get(frame.channel);
            if (!sub) return;
            const payload = this.parseData(frame.data);
            const direct = sub.listeners.get(eventName);
            if (direct) {
                for (const cb of direct) {
                    cb(payload);
                }
            }
            const dotted = !eventName.startsWith('.') ? sub.listeners.get(`.${eventName}`) : undefined;
            if (dotted) {
                for (const cb of dotted) {
                    cb(payload);
                }
            }
        }
    }

    private async sendSubscribe(sub: ChannelSubscription): Promise<void> {
        if (!this.socket || this.socket.readyState !== WebSocket.OPEN || !this.socketId) {
            return;
        }

        if (!sub.isPrivate) {
            sub.subscribing = true;
            this.sendFrame({
                event: 'pusher:subscribe',
                data: { channel: sub.channelName },
            });
            return;
        }

        sub.subscribing = true;
        const currentSocketId = this.socketId;
        const xsrf = getCookieValue('XSRF-TOKEN');

        try {
            const res = await fetch('/broadcasting/auth', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
                },
                body: JSON.stringify({
                    socket_id: currentSocketId,
                    channel_name: sub.channelName,
                }),
            });

            if (!res.ok) {
                sub.subscribing = false;
                return;
            }

            const authJson = (await res.json()) as { auth?: string; channel_data?: string };
            if (!authJson.auth) {
                sub.subscribing = false;
                return;
            }

            // Ensure channel is still needed and socket_id did not rotate during fetch.
            if (!this.channels.has(sub.channelName) || this.socketId !== currentSocketId) {
                sub.subscribing = false;
                return;
            }

            this.sendFrame({
                event: 'pusher:subscribe',
                data: {
                    auth: authJson.auth,
                    channel: sub.channelName,
                    ...(authJson.channel_data ? { channel_data: authJson.channel_data } : {}),
                },
            });
        } catch {
            sub.subscribing = false;
        }
    }
}

const sharedManager = new ReverbSocketManager();

export function subscribePublicChannel<T>(
    channel: string,
    eventName: string,
    callback: (payload: T) => void,
): () => void {
    return sharedManager.subscribe(channel, false, eventName, callback);
}

export function subscribePrivateChannel<T>(
    channel: string,
    eventName: string,
    callback: (payload: T) => void,
): () => void {
    return sharedManager.subscribe(channel, true, eventName, callback);
}

export function subscribeReverbStatus(listener: (status: ReverbConnectionStatus) => void): () => void {
    return sharedManager.onStatusChange(listener);
}
