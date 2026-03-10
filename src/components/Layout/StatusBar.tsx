import './StatusBar.css';
import { ArrowUp, ArrowDown } from 'lucide-react';
import { useProxyStore } from '../../store/proxyStore';
import { useTrafficStore } from '../../store/trafficStore';

export function StatusBar() {
    const { isConnected, mode } = useProxyStore();
    const { realtime } = useTrafficStore();

    function formatBytes(bytes: number) {
        if (bytes === 0) return '0 B';
        const k = 1024;
        const sizes = ['B', 'KB', 'MB', 'GB'];
        const i = Math.floor(Math.log(bytes) / Math.log(k));
        return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
    }

    return (
        <footer className="status-bar">
            <div className="status-left">
                <span className={`status-indicator ${isConnected ? 'success' : ''}`}></span>
                <span>{isConnected ? `已连接 · ${mode.toUpperCase()} 模式` : '已断开'}</span>
            </div>
            <div className="status-right">
                <div className="speed-info">
                    <ArrowUp size={14} className="text-muted" />
                    <span>{formatBytes(realtime.up)}/s</span>
                </div>
                <div className="speed-info">
                    <ArrowDown size={14} className="text-muted" />
                    <span>{formatBytes(realtime.down)}/s</span>
                </div>
            </div>
        </footer>
    );
}
