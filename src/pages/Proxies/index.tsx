import { useEffect, useState } from 'react';
import { useNodeStore } from '../../store/nodeStore';
import { useProxyStore } from '../../store/proxyStore';
import { Zap, Plus, X } from 'lucide-react';
import './Proxies.css';

export default function Proxies() {
    const { nodes, groups, activeGroup, setActiveGroup, fetchNodes, testLatency, addSubscription } = useNodeStore();
    const { activeNode, setActiveNode } = useProxyStore();
    const [isAddDialogOpen, setIsAddDialogOpen] = useState(false);
    const [subUrl, setSubUrl] = useState('');

    useEffect(() => {
        fetchNodes();
    }, [fetchNodes]);

    const handleAddSub = async () => {
        if (!subUrl) return;
        await addSubscription(subUrl);
        setSubUrl('');
        setIsAddDialogOpen(false);
    };

    return (
        <div className="proxies-container animate-slide-up">
            <div className="proxies-header">
                <div className="group-tabs">
                    {groups.map(group => (
                        <button
                            key={group}
                            className={`tab-btn ${activeGroup === group ? 'active' : ''}`}
                            onClick={() => setActiveGroup(group)}
                        >
                            {group}
                        </button>
                    ))}
                </div>
                <div className="actions">
                    <button className="action-btn" onClick={() => setIsAddDialogOpen(true)}>
                        <Plus size={16} />
                        Add Node/Sub
                    </button>
                    <button className="action-btn primary">
                        <Zap size={16} />
                        测速
                    </button>
                </div>
            </div>

            {isAddDialogOpen && (
                <div className="dialog-overlay" onClick={() => setIsAddDialogOpen(false)}>
                    <div className="dialog-content" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>Add Subscription</h3>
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
                        className={`node-card ${activeNode === node.id ? 'active' : ''}`}
                        onClick={() => setActiveNode(node.id)}
                    >
                        <div className="node-header">
                            <span className="node-name">{node.name}</span>
                            <span className="node-type">{node.type}</span>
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
