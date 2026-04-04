import { useEffect, useState, useCallback } from 'react';
import { useNodeStore } from '../../store/nodeStore';
import { useProxyStore } from '../../store/proxyStore';
import { Zap, Plus, X, Trash2, Check, ClipboardPaste } from 'lucide-react';
import './Proxies.css';

export default function Proxies() {
    const { nodes, fetchNodes, testLatency, addSubscription, deleteNode, addNodeFromUri, pingAll } = useNodeStore();
    const { activeNodeId, selectNode } = useProxyStore();
    const [isAddDialogOpen, setIsAddDialogOpen] = useState(false);
    const [subUrl, setSubUrl] = useState('');
    const [pasteToast, setPasteToast] = useState('');

    useEffect(() => {
        fetchNodes();
    }, [fetchNodes]);

    // Ctrl+V paste handler for URI import
    const handlePaste = useCallback(async (e: KeyboardEvent) => {
        if (e.ctrlKey && e.key === 'v') {
            // Only intercept if no input is focused
            const active = document.activeElement;
            if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) return;

            try {
                const text = await navigator.clipboard.readText();
                if (text && (text.startsWith('vmess://') || text.startsWith('vless://') ||
                    text.startsWith('ss://') || text.startsWith('trojan://'))) {
                    e.preventDefault();
                    const ok = await addNodeFromUri(text);
                    setPasteToast(ok ? '✅ Node imported successfully!' : '❌ Failed to import node');
                    setTimeout(() => setPasteToast(''), 2500);
                }
            } catch {
                // Clipboard API may fail silently
            }
        }
    }, [addNodeFromUri]);

    useEffect(() => {
        window.addEventListener('keydown', handlePaste);
        return () => window.removeEventListener('keydown', handlePaste);
    }, [handlePaste]);

    const handleAddSub = async () => {
        if (!subUrl.trim()) return;
        try {
            await addSubscription(subUrl.trim());
            setSubUrl('');
            setIsAddDialogOpen(false);
            setPasteToast('✅ Subscription added successfully!');
            setTimeout(() => setPasteToast(''), 2500);
        } catch (e: any) {
            alert(`Failed to add: ${e}`);
        }
    };

    const handleSelectNode = (nodeId: string) => {
        selectNode(nodeId);
    };

    const handleDeleteNode = (e: React.MouseEvent, nodeId: string) => {
        e.stopPropagation();
        deleteNode(nodeId);
    };

    return (
        <div className="proxies-container animate-slide-up">
            <div className="proxies-header">
                <h2 className="proxies-title">Proxy Nodes ({nodes.length})</h2>
                <div className="actions">
                    <button className="action-btn" onClick={() => setIsAddDialogOpen(true)}>
                        <Plus size={16} />
                        Add Node
                    </button>
                    <button className="action-btn primary" onClick={() => pingAll()}>
                        <Zap size={16} />
                        Ping All
                    </button>
                </div>
            </div>

            {pasteToast && (
                <div className="paste-toast">{pasteToast}</div>
            )}

            <div className="paste-hint">
                <ClipboardPaste size={14} />
                <span>Ctrl+V to paste VMess / VLess / SS / Trojan URI</span>
            </div>

            {isAddDialogOpen && (
                <div className="dialog-overlay" onClick={() => setIsAddDialogOpen(false)}>
                    <div className="dialog-content" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>Add Node / Subscription</h3>
                            <button className="close-btn" onClick={() => setIsAddDialogOpen(false)}>
                                <X size={20} />
                            </button>
                        </div>
                        <div className="dialog-body">
                            <input
                                type="text"
                                placeholder="Paste URI or Subscription link..."
                                value={subUrl}
                                onChange={e => setSubUrl(e.target.value)}
                                className="sub-input"
                            />
                        </div>
                        <div className="dialog-footer">
                            <button className="btn-cancel" onClick={() => setIsAddDialogOpen(false)}>Cancel</button>
                            <button className="btn-ok" onClick={handleAddSub}>Confirm</button>
                        </div>
                    </div>
                </div>
            )}

            <div className="node-grid">
                {nodes.map(node => (
                    <div
                        key={node.id}
                        className={`node-card ${activeNodeId === node.id ? 'active' : ''}`}
                        onClick={() => handleSelectNode(node.id)}
                    >
                        <div className="node-header">
                            <div className="node-select-indicator">
                                {activeNodeId === node.id ? (
                                    <div className="node-toggle on"><Check size={12} /></div>
                                ) : (
                                    <div className="node-toggle off" />
                                )}
                                <span className="node-name">{node.name}</span>
                            </div>
                            <div className="node-header-actions">
                                <span className="node-type">{node.type}</span>
                                <button
                                    className="node-delete-btn"
                                    onClick={(e) => handleDeleteNode(e, node.id)}
                                    title="Delete node"
                                >
                                    <Trash2 size={14} />
                                </button>
                            </div>
                        </div>
                        <div className="node-footer">
                            <div
                                className="delay-indicator"
                                style={{ backgroundColor: getDelayColor(node.delay) }}
                            />
                            <span className="node-delay">{node.delay !== undefined ? `${node.delay} ms` : '-'}</span>
                            <button
                                className="test-btn"
                                onClick={(e) => {
                                    e.stopPropagation();
                                    testLatency(node.id);
                                }}
                            >
                                Ping
                            </button>
                        </div>
                    </div>
                ))}
                {nodes.length === 0 && (
                    <div className="empty-nodes">
                        <p>No proxy nodes yet.</p>
                        <p>Click "Add Node" or press Ctrl+V to paste a URI.</p>
                    </div>
                )}
            </div>
        </div>
    );
}

function getDelayColor(delay?: number) {
    if (delay === undefined || delay === -1) return 'var(--text-muted)';
    if (delay < 100) return 'var(--color-success)';
    if (delay < 200) return 'var(--color-warning)';
    return 'var(--color-danger)';
}

