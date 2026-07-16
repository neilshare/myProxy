import { useEffect, type ReactNode } from 'react';
import type { AppPath } from '../../App';
import { Sidebar } from './Sidebar';
import { StatusBar } from './StatusBar';
import { useNodeStore } from '../../store/nodeStore';
import { useProxyStore } from '../../store/proxyStore';
import { useTrafficStore } from '../../store/trafficStore';
import './AppLayout.css';

interface AppLayoutProps {
    children: ReactNode;
    currentPath: AppPath;
}

export function AppLayout({ children, currentPath }: AppLayoutProps) {
    const addSubscription = useNodeStore(state => state.addSubscription);
    const isConnected = useProxyStore(state => state.isConnected);
    const startPolling = useTrafficStore(state => state.startPolling);
    const stopPolling = useTrafficStore(state => state.stopPolling);

    useEffect(() => {
        if (isConnected) {
            startPolling();
        } else {
            stopPolling();
        }
    }, [isConnected, startPolling, stopPolling]);

    useEffect(() => {
        const handlePaste = async (e: ClipboardEvent) => {
            // Ignore paste if user is typing in an input or textarea
            const target = e.target as HTMLElement;
            if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA') {
                return;
            }

            const text = e.clipboardData?.getData('text');
            if (text) {
                // Check if it looks like a proxy URI or a base64 encoded string
                if (/^(vmess|vless|trojan|ss):\/\//i.test(text.trim())) {
                    try {
                        await addSubscription(text.trim());
                        console.log('Successfully imported node via paste');
                    } catch (err) {
                        console.error('Failed to import node via paste', err);
                    }
                }
            }
        };

        window.addEventListener('paste', handlePaste);
        return () => window.removeEventListener('paste', handlePaste);
    }, [addSubscription]);

    return (
        <div className="app-container">
            <Sidebar currentPath={currentPath} />
            <main className="main-content">
                {children}
            </main>
            <StatusBar />
        </div>
    );
}
