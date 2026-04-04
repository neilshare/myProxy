import { ResponsiveContainer, AreaChart, Area, XAxis, YAxis, CartesianGrid, Tooltip } from 'recharts';
import { useState, useEffect } from 'react';
import { useTrafficStore } from '../../store/trafficStore';
import { useProxyStore } from '../../store/proxyStore';
import { invoke } from '@tauri-apps/api/core';
import './Traffic.css';

interface Connection {
    id: string;
    host: string;
    network: string;
    process: string;
    upload: number;
    download: number;
    rule: string;
    chains: string[];
    start: string;
}

interface TrafficPoint {
    time: string;
    upload: number;
    download: number;
}

export default function Traffic() {
    const { realtime, total, isPolling, startPolling, stopPolling } = useTrafficStore();
    const { isConnected } = useProxyStore();
    const [trafficData, setTrafficData] = useState<TrafficPoint[]>([]);
    const [connections, setConnections] = useState<Connection[]>([]);
    const [showConnections, setShowConnections] = useState(false);

    // Initialize traffic data with empty points
    useEffect(() => {
        const initialData: TrafficPoint[] = [];
        const now = new Date();
        for (let i = 6; i >= 0; i--) {
            const time = new Date(now.getTime() - i * 5000);
            initialData.push({
                time: time.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', second: '2-digit' }),
                upload: 0,
                download: 0
            });
        }
        setTrafficData(initialData);
    }, []);

    // Start/stop polling based on connection state
    useEffect(() => {
        if (isConnected && !isPolling) {
            startPolling();
        } else if (!isConnected && isPolling) {
            stopPolling();
        }
        return () => {
            if (isPolling) stopPolling();
        };
    }, [isConnected, isPolling, startPolling, stopPolling]);

    // Update traffic chart data
    useEffect(() => {
        if (realtime.up > 0 || realtime.down > 0) {
            setTrafficData(prev => {
                const newData = [...prev.slice(1)];
                const now = new Date();
                newData.push({
                    time: now.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', second: '2-digit' }),
                    upload: realtime.up,
                    download: realtime.down
                });
                return newData;
            });
        }
    }, [realtime.up, realtime.down]);

    // Fetch connections periodically
    useEffect(() => {
        if (!isConnected) return;

        const fetchConnections = async () => {
            try {
                const result = await invoke<any>('get_connections');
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

    return (
        <div className="traffic-container animate-fade-in">
            <div className="traffic-header">
                <h1>网络流量监控</h1>
                <div className="traffic-stats">
                    <div className="stat">
                        <span className="stat-label">上传</span>
                        <span className="stat-value">{formatSpeed(realtime.up)}</span>
                        <span className="stat-total">总计: {formatBytes(total.up)}</span>
                    </div>
                    <div className="stat">
                        <span className="stat-label">下载</span>
                        <span className="stat-value">{formatSpeed(realtime.down)}</span>
                        <span className="stat-total">总计: {formatBytes(total.down)}</span>
                    </div>
                    <div className="stat">
                        <span className="stat-label">连接数</span>
                        <span className="stat-value">{realtime.connections}</span>
                    </div>
                </div>
            </div>

            <div className="traffic-actions">
                <button 
                    className={`toggle-btn ${showConnections ? 'active' : ''}`}
                    onClick={() => setShowConnections(!showConnections)}
                >
                    {showConnections ? '隐藏连接详情' : '显示连接详情'}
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
                        <XAxis dataKey="time" stroke="var(--text-muted)" fontSize={12} tickMargin={10} />
                        <YAxis stroke="var(--text-muted)" fontSize={12} tickFormatter={(val) => `${val} KB/s`} />
                        <CartesianGrid strokeDasharray="3 3" stroke="var(--border-color)" vertical={false} />
                        <Tooltip
                            contentStyle={{ backgroundColor: 'var(--bg-card)', borderColor: 'var(--border-color)', borderRadius: '8px' }}
                            itemStyle={{ color: 'var(--text-main)' }}
                        />
                        <Area type="monotone" dataKey="download" stroke="#3FB950" fillOpacity={1} fill="url(#colorDown)" name="下载" />
                        <Area type="monotone" dataKey="upload" stroke="#58A6FF" fillOpacity={1} fill="url(#colorUp)" name="上传" />
                    </AreaChart>
                </ResponsiveContainer>
            </div>

            {showConnections && (
                <div className="connections-panel">
                    <div className="connections-header">
                        <h3>活跃连接</h3>
                        <span className="connection-count">{connections.length} 个连接</span>
                    </div>
                    {connections.length === 0 ? (
                        <div className="no-connections">暂无活跃连接</div>
                    ) : (
                        <div className="connections-list">
                            {connections.map((conn) => (
                                <div key={conn.id} className="connection-item">
                                    <div className="connection-main">
                                        <span className="connection-host">{conn.host}</span>
                                        <span className="connection-process">{conn.process || 'N/A'}</span>
                                    </div>
                                    <div className="connection-details">
                                        <span className="connection-network">{conn.network}</span>
                                        <span className="connection-rule">{conn.rule}</span>
                                        <span className="connection-traffic">
                                            ↑{formatBytes(conn.upload)} ↓{formatBytes(conn.download)}
                                        </span>
                                        <span className="connection-time">{conn.start}</span>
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
