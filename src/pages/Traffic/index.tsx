import { ResponsiveContainer, AreaChart, Area, XAxis, YAxis, CartesianGrid, Tooltip } from 'recharts';
import { useState, useEffect } from 'react';
import { useTrafficStore } from '../../store/trafficStore';
import { useProxyStore } from '../../store/proxyStore';
import { useSettingsStore } from '../../store/settingsStore';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import './Traffic.css';

interface Connection {
    id: string;
    metadata: {
        host: string;
        network: string;
        destinationIP: string;
        destinationPort: string;
        type: string;
    };
    upload: number;
    download: number;
    rule: string;
    chains: string[];
    start: string;
}

interface TrafficPoint {
    time: number;
    upload: number;
    download: number;
}

interface ConnectionsResponse {
    connections?: Connection[];
}

function createInitialTrafficData(): TrafficPoint[] {
    const initialData: TrafficPoint[] = [];
    const now = new Date();
    for (let i = 6; i >= 0; i--) {
        initialData.push({
            time: now.getTime() - i * 5000,
            upload: 0,
            download: 0
        });
    }
    return initialData;
}

export default function Traffic() {
    const { t, i18n } = useTranslation();
    const realtime = useTrafficStore((state) => state.realtime);
    const total = useTrafficStore((state) => state.total);
    const isPolling = useTrafficStore((state) => state.isPolling);
    const isConnected = useProxyStore((state) => state.isConnected);
    const timeLocale = i18n.language === 'zh-CN' ? 'zh-CN' : 'en-US';
    const [trafficData, setTrafficData] = useState<TrafficPoint[]>(createInitialTrafficData);
    const [connections, setConnections] = useState<Connection[]>([]);
    const [showConnections, setShowConnections] = useState(false);

    const trafficTickRate = useSettingsStore((state) => state.trafficTickRate);

    // Update traffic chart data periodically to avoid jumps and properly drop to 0
    useEffect(() => {
        if (!isPolling) return;
        
        const interval = setInterval(() => {
            const currentRealtime = useTrafficStore.getState().realtime;
            setTrafficData(prev => {
                const newData = [...prev.slice(1)];
                newData.push({
                    time: Date.now(),
                    upload: currentRealtime.up,
                    download: currentRealtime.down
                });
                return newData;
            });
        }, trafficTickRate); 
        
        return () => clearInterval(interval);
    }, [isPolling, trafficTickRate]);

    // Fetch connections periodically
    useEffect(() => {
        if (!isConnected) return;

        const fetchConnections = async () => {
            try {
                const result = await invoke<ConnectionsResponse>('get_connections');
                if (result && Array.isArray(result.connections)) {
                    setConnections(result.connections);
                }
            } catch (e) {
                console.error('Failed to fetch connections:', e);
            }
        };

        fetchConnections();
        const interval = setInterval(fetchConnections, 2000);
        return () => clearInterval(interval);
    }, [isConnected]);

    const formatBytes = (bytes: number) => {
        if (bytes === 0) return '0 B';
        const k = 1024;
        const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
        const i = Math.floor(Math.log(bytes) / Math.log(k));
        return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
    };

    const formatSpeed = (bytes: number) => {
        return formatBytes(bytes) + '/s';
    };

    const formatSpeedTick = (value: number) => {
        if (value === 0) return '0';
        const k = 1024;
        const sizes = ['B/s', 'KB/s', 'MB/s', 'GB/s'];
        const i = Math.floor(Math.log(value) / Math.log(k));
        return `${(value / Math.pow(k, i)).toFixed(1)} ${sizes[i]}`;
    };

    return (
        <div className="traffic-container animate-fade-in">
            <div className="traffic-header">
                <h1>{t('traffic.title')}</h1>
                <div className="traffic-stats">
                    <div className="stat">
                        <span className="stat-label">{t('traffic.upload')}</span>
                        <span className="stat-value">{formatSpeed(realtime.up)}</span>
                        <span className="stat-total">{t('traffic.total')}: {formatBytes(total.up)}</span>
                    </div>
                    <div className="stat">
                        <span className="stat-label">{t('traffic.download')}</span>
                        <span className="stat-value">{formatSpeed(realtime.down)}</span>
                        <span className="stat-total">{t('traffic.total')}: {formatBytes(total.down)}</span>
                    </div>
                    <div className="stat">
                        <span className="stat-label">{t('traffic.connections')}</span>
                        <span className="stat-value">{realtime.connections}</span>
                    </div>
                </div>
            </div>

            <div className="traffic-actions">
                <button 
                    className={`toggle-btn ${showConnections ? 'active' : ''}`}
                    onClick={() => setShowConnections(!showConnections)}
                >
                    {showConnections ? t('traffic.hideDetails') : t('traffic.showDetails')}
                </button>
            </div>

            <div className="chart-wrapper">
                <ResponsiveContainer width="100%" height="100%">
                    <AreaChart data={trafficData} margin={{ top: 10, right: 30, left: 0, bottom: 0 }}>
                        <defs>
                            <linearGradient id="colorDown" x1="0" y1="0" x2="0" y2="1">
                                <stop offset="5%" stopColor="#3FB950" stopOpacity={0.3} />
                                <stop offset="95%" stopColor="#3FB950" stopOpacity={0} />
                            </linearGradient>
                            <linearGradient id="colorUp" x1="0" y1="0" x2="0" y2="1">
                                <stop offset="5%" stopColor="#58A6FF" stopOpacity={0.3} />
                                <stop offset="95%" stopColor="#58A6FF" stopOpacity={0} />
                            </linearGradient>
                        </defs>
                        <XAxis
                            dataKey="time"
                            stroke="var(--text-muted)"
                            fontSize={12}
                            tickMargin={10}
                            minTickGap={30}
                            tickFormatter={(value: number) => new Date(value).toLocaleTimeString(timeLocale, {
                                hour: '2-digit',
                                minute: '2-digit',
                                second: '2-digit'
                            })}
                        />
                        <YAxis stroke="var(--text-muted)" fontSize={12} tickFormatter={formatSpeedTick} width={80} />
                        <CartesianGrid strokeDasharray="3 3" stroke="var(--border-color)" vertical={false} />
                        <Tooltip
                            contentStyle={{ backgroundColor: 'var(--bg-card)', borderColor: 'var(--border-color)', borderRadius: '8px' }}
                            itemStyle={{ color: 'var(--text-main)' }}
                            formatter={(value: unknown, name: unknown) => [formatSpeed(Number(value) || 0), String(name)]}
                            labelFormatter={(label) => `${t('traffic.time')}: ${new Date(Number(label)).toLocaleTimeString(timeLocale, {
                                hour: '2-digit',
                                minute: '2-digit',
                                second: '2-digit'
                            })}`}
                        />
                        <Area type="monotone" dataKey="download" stroke="#3FB950" fillOpacity={1} fill="url(#colorDown)" name={t('traffic.download')} isAnimationActive={false} />
                        <Area type="monotone" dataKey="upload" stroke="#58A6FF" fillOpacity={1} fill="url(#colorUp)" name={t('traffic.upload')} isAnimationActive={false} />
                    </AreaChart>
                </ResponsiveContainer>
            </div>

            {showConnections && (
                <div className="connections-panel">
                    <div className="connections-header">
                        <h3>{t('traffic.activeConnections')}</h3>
                        <span className="connection-count">{connections.length} {t('traffic.count')}</span>
                    </div>
                    {connections.length === 0 ? (
                        <div className="no-connections">{t('traffic.noConnections')}</div>
                    ) : (
                        <div className="connections-list">
                            {connections.map((conn) => (
                                <div key={conn.id} className="connection-item">
                                    <div className="connection-main">
                                        <span className="connection-host">
                                            {conn.metadata.host || conn.metadata.destinationIP}
                                        </span>
                                        <span className="connection-dest">
                                            {conn.metadata.destinationIP}:{conn.metadata.destinationPort}
                                        </span>
                                    </div>
                                    <div className="connection-details">
                                        <span className="connection-network">
                                            {conn.metadata.network.toUpperCase()} ({conn.metadata.type})
                                        </span>
                                        <span className="connection-rule">{conn.rule}</span>
                                        <span className="connection-traffic">
                                            ↑{formatBytes(conn.upload)} ↓{formatBytes(conn.download)}
                                        </span>
                                        <span className="connection-time">
                                            {new Date(conn.start).toLocaleTimeString(timeLocale, {
                                                hour: '2-digit',
                                                minute: '2-digit',
                                                second: '2-digit'
                                            })}
                                        </span>
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}
                </div>
            )}
        </div>
    );
}
