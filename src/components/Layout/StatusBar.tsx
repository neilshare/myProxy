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
                <div className="status-info">
                    <span className={`status-indicator ${isConnected ? 'success' : 'off'}`} />
                    <span className={`status-text ${isConnected ? 'active' : ''}`}>
                        {isConnected ? `CONNECTED · ${mode.toUpperCase()} MODE` : 'DISCONNECTED'}
                    </span>
                </div>
            </div>
            <div className="status-right">
                <div className="speed-info">
                    <ArrowUp size={12} className="speed-icon up" />
                    <span>{formatBytes(realtime.up)}/S</span>
                </div>
                <div className="speed-info">
                    <ArrowDown size={12} className="speed-icon down" />
                    <span>{formatBytes(realtime.down)}/S</span>
                </div>
            </div>
        </footer>
    );
}
