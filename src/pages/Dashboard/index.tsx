import { useTranslation } from 'react-i18next';
import { useProxyStore } from '../../store/proxyStore';
import { useNodeStore } from '../../store/nodeStore';
import { useTrafficStore } from '../../store/trafficStore';
import './Dashboard.css';
import { Activity, Zap, ShieldCheck } from 'lucide-react';

export default function Dashboard() {
    const { t } = useTranslation();
    const { mode, setMode, isConnected, activeNodeId } = useProxyStore();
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

            <div className="status-cards">
                <div className="card status-overview">
                    <div className="card-header">
                        <h2 className="card-title">连接状态</h2>
                        <div className={`status-badge ${isConnected ? 'active' : ''}`}>
                            {isConnected ? '已连接' : '已断开'}
                        </div>
                    </div>

                    <div className="mode-selector">
                        <button
                            className={`mode-btn ${mode === 'off' ? 'active' : ''}`}
                            onClick={() => setMode('off')}
                        >
                            {t('dashboard.modeOff')}
                        </button>
                        <button
                            className={`mode-btn ${mode === 'system' ? 'active' : ''}`}
                            onClick={() => setMode('system')}
                        >
                            {t('dashboard.modeSystem')}
                        </button>
                        <button
                            className={`mode-btn ${mode === 'tun' ? 'active' : ''}`}
                            onClick={() => setMode('tun')}
                        >
                            {t('dashboard.modeTun')}
                        </button>
                    </div>

                    <div className="node-info">
                        <span className="label">当前节点: </span>
                        <span className="value">{activeNode?.name || '未选择或直连'}</span>
                    </div>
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
