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
                        <h2 className="card-title">连接状态</h2>
                        <div
                            className={`status-badge ${isConnected ? 'active' : ''} ${isConnecting ? 'connecting' : ''}`}
                            onClick={() => !isConnecting && toggleConnect()}
                            style={{ cursor: isConnecting ? 'not-allowed' : 'pointer' }}
                            title={isConnecting ? '连接中...' : '点击切换连接状态'}
                        >
                            {isConnecting ? '连接中...' : (isConnected ? '已连接' : '已断开')}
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
                            {isConnecting ? '正在连接...' : (t('dashboard.modeOff') === '关闭' ? '立即连接' : 'Connect Now')}
                        </button>
                    )}

                    <div className="node-info">
                        <span className="label">当前节点: </span>
                        <span className="value">{activeNode?.name || '未选择或直连'}</span>
                    </div>
                    
                    {isConnected && (
                        <div className="health-status">
                            <div className={`health-indicator ${isHealthy ? 'healthy' : 'unhealthy'}`}>
                                <Heart size={16} className={isHealthy ? '' : 'broken'} />
                                <span className="health-text">
                                    {isHealthy ? '代理服务正常' : '代理服务异常'}
                                </span>
                            </div>
                            {lastHealthCheck && (
                                <span className="health-time">
                                    最后检查: {new Date(lastHealthCheck).toLocaleTimeString()}
                                </span>
                            )}
                        </div>
                    )}
                </div>

                <div className="card stats-overview">
                    <div className="stat-item">
                        <div className="stat-icon"><Activity size={24} /></div>
                        <div className="stat-data">
                            <span className="stat-label">今日流量</span>
                            <span className="stat-value">{formatBytes(total.up + total.down)}</span>
                        </div>
                    </div>
                    <div className="stat-item">
                        <div className="stat-icon"><Zap size={24} /></div>
                        <div className="stat-data">
                            <span className="stat-label">当前速度</span>
                            <span className="stat-value text-success">{formatBytes(realtime.down)}/s</span>
                        </div>
                    </div>
                    <div className="stat-item">
                        <div className="stat-icon"><ShieldCheck size={24} /></div>
                        <div className="stat-data">
                            <span className="stat-label">活跃连接</span>
                            <span className="stat-value text-primary">{realtime.connections}</span>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    );
}
