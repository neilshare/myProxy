import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useProxyStore } from '../../store/proxyStore';
import { useNodeStore } from '../../store/nodeStore';
import { useTrafficStore } from '../../store/trafficStore';
import './Dashboard.css';
import { Activity, Zap, ShieldCheck, Heart, X, ChevronRight } from 'lucide-react';

export default function Dashboard() {
    const { t } = useTranslation();
    const { 
        mode, setMode, isConnected, isConnecting, activeNodeId, selectNode,
        toggleConnect, lastError, clearError, isHealthy, lastHealthCheck 
    } = useProxyStore();
    const { nodes, testLatency } = useNodeStore();
    const activeNode = nodes.find(n => n.id === activeNodeId);
    const { realtime, total } = useTrafficStore();
    
    const [isPanelOpen, setIsPanelOpen] = useState(false);

    function formatBytes(bytes: number) {
        if (bytes === 0) return '0 B';
        const k = 1024;
        const sizes = ['B', 'KB', 'MB', 'GB'];
        const i = Math.floor(Math.log(bytes) / Math.log(k));
        return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
    }

    const handleSelectNode = (id: string) => {
        selectNode(id);
        setIsPanelOpen(false);
    };

    return (
        <div className="dashboard-container animate-fade-in">
            <h1 className="page-title">{t('dashboard.title')}</h1>

            {lastError && (
                <div className="error-banner animate-slide-down">
                    <span className="error-message">{lastError}</span>
                    <button className="clear-error" onClick={clearError}>✕</button>
                </div>
            )}

            <div className="status-cards">
                <div className="card status-overview">
                    <div className="card-header">
                        <h2 className="card-title">{t('dashboard.statusTitle')}</h2>
                        <div
                            className={`status-badge ${isConnected ? 'active' : ''} ${isConnecting ? 'connecting' : ''}`}
                            onClick={() => !isConnecting && toggleConnect()}
                            style={{ cursor: isConnecting ? 'not-allowed' : 'pointer' }}
                            title={t('dashboard.clickToToggle')}
                        >
                            {isConnecting ? t('dashboard.statusConnecting') : (isConnected ? t('dashboard.statusActive') : t('dashboard.statusInactive'))}
                        </div>
                    </div>

                    <div className="mode-selector">
                        <button
                            className={`mode-btn ${mode === 'off' ? 'active' : ''}`}
                            onClick={() => setMode('off')}
                            disabled={isConnecting}
                        >
                            {t('dashboard.modeOff')}
                        </button>
                        <button
                            className={`mode-btn ${mode === 'system' ? 'active' : ''}`}
                            onClick={() => setMode('system')}
                            disabled={isConnecting}
                        >
                            {t('dashboard.modeSystem')}
                        </button>
                        <button
                            className={`mode-btn ${mode === 'tun' ? 'active' : ''}`}
                            onClick={() => setMode('tun')}
                            disabled={isConnecting}
                        >
                            {t('dashboard.modeTun')}
                        </button>
                    </div>

                    {!isConnected && (
                        <button 
                            className={`dashboard-connect-btn ${isConnecting ? 'loading' : ''}`} 
                            onClick={() => toggleConnect()}
                            disabled={isConnecting}
                        >
                            {isConnecting ? t('dashboard.statusConnecting') : t('dashboard.connectNow')}
                        </button>
                    )}

                    <div className="node-info node-info-clickable" onClick={() => setIsPanelOpen(true)}>
                        <div className="node-info-text">
                            <span className="label">{t('dashboard.currentNode')}: </span>
                            <span className="value">{activeNode?.name || t('dashboard.noNode')}</span>
                        </div>
                        <ChevronRight size={16} className="text-muted" />
                    </div>
                    
                    {isConnected && (
                        <div className="health-status">
                            <div className={`health-indicator ${isHealthy ? 'healthy' : 'unhealthy'}`}>
                                <Heart size={16} className={isHealthy ? '' : 'broken'} />
                                <span className="health-text">
                                    {isHealthy ? t('dashboard.healthy') : t('dashboard.unhealthy')}
                                </span>
                            </div>
                            {lastHealthCheck && (
                                <span className="health-time">
                                    {t('dashboard.lastCheck')}: {new Date(lastHealthCheck).toLocaleTimeString()}
                                </span>
                            )}
                        </div>
                    )}
                </div>

                <div className="card stats-overview">
                    <div className="stat-item">
                        <div className="stat-icon"><Activity size={24} /></div>
                        <div className="stat-data">
                            <span className="stat-label">{t('dashboard.todayTraffic')}</span>
                            <div className="stat-value-group">
                                <span className="stat-value-sub">↑ {formatBytes(total.up)}</span>
                                <span className="stat-value-sub">↓ {formatBytes(total.down)}</span>
                            </div>
                        </div>
                    </div>
                    <div className="stat-item">
                        <div className="stat-icon"><Zap size={24} /></div>
                        <div className="stat-data">
                            <span className="stat-label">{t('dashboard.currentSpeed')}</span>
                            <div className="stat-value-group">
                                <span className="stat-value-sub text-primary">↑ {formatBytes(realtime.up)}/s</span>
                                <span className="stat-value-sub text-success">↓ {formatBytes(realtime.down)}/s</span>
                            </div>
                        </div>
                    </div>
                    <div className="stat-item">
                        <div className="stat-icon"><ShieldCheck size={24} /></div>
                        <div className="stat-data">
                            <span className="stat-label">{t('dashboard.activeConnections')}</span>
                            <span className="stat-value text-primary">{realtime.connections}</span>
                        </div>
                    </div>
                </div>
            </div>

            {/* Node Selection Side Panel */}
            {isPanelOpen && (
                <>
                    <div className="panel-backdrop" onClick={() => setIsPanelOpen(false)} />
                    <div className="node-side-panel">
                        <div className="panel-header">
                            <h3>{t('dashboard.selectNode')}</h3>
                            <button className="panel-close-btn" onClick={() => setIsPanelOpen(false)}>
                                <X size={20} />
                            </button>
                        </div>
                        <div className="panel-content">
                            <div className="dashboard-node-list">
                                {nodes.map(node => (
                                    <div 
                                        key={node.id} 
                                        className={`dashboard-node-item ${activeNodeId === node.id ? 'active' : ''}`}
                                        onClick={() => handleSelectNode(node.id)}
                                    >
                                        <div className="node-item-info">
                                            <span className="node-item-name">{node.name}</span>
                                            <span className="node-item-meta">{node.type} | {node.config?.server || 'unknown'}</span>
                                        </div>
                                        <div className="node-item-actions" onClick={e => e.stopPropagation()}>
                                            <span 
                                                className="node-item-delay" 
                                                style={{ color: getDelayColor(node.delay) }}
                                                onClick={() => testLatency(node.id)}
                                                title={t('proxies.ping')}
                                            >
                                                {node.delay !== undefined ? `${node.delay} ms` : <Zap size={14} />}
                                            </span>
                                        </div>
                                    </div>
                                ))}
                                {nodes.length === 0 && (
                                    <div className="empty-state">
                                        {t('proxies.noNodes')}
                                    </div>
                                )}
                            </div>
                        </div>
                    </div>
                </>
            )}
        </div>
    );
}

function getDelayColor(delay?: number) {
    if (delay === undefined || delay === -1) return 'var(--text-muted)';
    if (delay < 100) return 'var(--color-success)';
    if (delay < 200) return 'var(--color-warning)';
    return 'var(--color-danger)';
}
