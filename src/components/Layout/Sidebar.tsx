import { Link, useLocation } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { Home, Globe, Shield, Activity, FileText, Settings, Power } from 'lucide-react';
import { useProxyStore } from '../../store/proxyStore';
import './Sidebar.css';

export function Sidebar() {
    const { t } = useTranslation();
    const location = useLocation();
    const { isConnected, toggleConnect } = useProxyStore();

    const navItems = [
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
                    const isActive = location.pathname === item.path;
                    return (
                        <Link
                            key={item.path}
                            to={item.path}
                            className={`nav-item ${isActive ? 'active' : ''}`}
                        >
                            <item.icon size={20} />
                            <span>{item.label}</span>
                        </Link>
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
