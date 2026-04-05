import { useTranslation } from 'react-i18next';
import { useProxyStore } from '../../store/proxyStore';
import { useNodeStore } from '../../store/nodeStore';
import { useTrafficStore } from '../../store/trafficStore';
import './Dashboard.css';
import { Activity, Zap, ShieldCheck, Heart } from 'lucide-react';

export default function Dashboard() {
    const { t } = useTranslation();
    const { mode, setMode, isConnected, isConnecting, activeNodeId, toggleConnect, lastError, clearError, isHealthy, lastHealthCheck } = useProxyStore();
    const { nodes } = useNodeStore();
    const activeNode = nodes.find(n => n.id === activeNodeId);
    const { realtime, total } = useTrafficStore();

    function formatBytes(bytes: number) {
        if (bytes === 0) return '0 B';
        const k = 1024;
        const sizes = ['B', 'KB', 'MB', 'GB'];
        const i = Math.floor(Math.log(bytes) / Math.log(k));
        return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
    }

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

                    <div className="node-info">
                        <span className="label">{t('dashboard.currentNode')}: </span>
                        <span className="value">{activeNode?.name || t('dashboard.noNode')}</span>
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
        </div>
    );
}
