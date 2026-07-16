import { useTranslation } from 'react-i18next';
import { Home, Globe, Shield, Activity, FileText, Settings, Power } from 'lucide-react';
import { useProxyStore } from '../../store/proxyStore';
import './Sidebar.css';
import type { AppPath } from '../../App';

interface SidebarProps {
    currentPath: AppPath;
}

export function Sidebar({ currentPath }: SidebarProps) {
    const { t } = useTranslation();
    const isConnected = useProxyStore(s => s.isConnected);
    const toggleConnect = useProxyStore(s => s.toggleConnect);

    const navItems: Array<{ path: AppPath; icon: typeof Home; label: string }> = [
        { path: '/', icon: Home, label: t('nav.dashboard') },
        { path: '/proxies', icon: Globe, label: t('nav.proxies') },
        { path: '/rules', icon: Shield, label: t('nav.rules') },
        { path: '/logs', icon: FileText, label: t('nav.logs') },
        { path: '/traffic', icon: Activity, label: t('nav.traffic') },
        { path: '/settings', icon: Settings, label: t('nav.settings') },
    ];

    return (
        <aside className="sidebar">
            <div className="sidebar-header">
                <h1 className="sidebar-title">myProxy</h1>
            </div>
            <nav className="sidebar-nav">
                {navItems.map((item) => {
                    const isActive = currentPath === item.path;
                    return (
                        <a
                            key={item.path}
                            href={`#${item.path}`}
                            className={`nav-item ${isActive ? 'active' : ''}`}
                            aria-current={isActive ? 'page' : undefined}
                        >
                            <item.icon size={20} />
                            <span>{item.label}</span>
                        </a>
                    );
                })}
            </nav>
            <div className="sidebar-footer">
                <button
                    className={`connect-toggle-btn ${isConnected ? 'active' : ''}`}
                    onClick={() => toggleConnect()}
                >
                    <Power size={18} />
                    <span>{isConnected ? t('nav.connected') : t('nav.clickToConnect')}</span>
                </button>
                <p className="author-info">Author: Neil Z</p>
            </div>
        </aside>
    );
}
