import { useEffect, useState, useCallback, useRef } from 'react';
import { useNodeStore } from '../../store/nodeStore';
import type { Node } from '../../store/nodeStore';
import { useProxyStore } from '../../store/proxyStore';
import { useSettingsStore } from '../../store/settingsStore';
import { useTranslation } from 'react-i18next';
import { 
    Zap, Plus, X, Trash2, Check, ClipboardPaste, 
    LayoutGrid, List, AlertTriangle, Loader2 
} from 'lucide-react';
import './Proxies.css';

export default function Proxies() {
    const { t } = useTranslation();
    const { 
        nodes, fetchNodes, testLatency, addSubscription, deleteNode, 
        addNodeFromUri, pingAll, pingNodes, deleteNodes 
    } = useNodeStore();
    const { activeNodeId, selectNode } = useProxyStore();
    const { proxiesViewMode, setProxiesViewMode } = useSettingsStore();
    
    const [isAddDialogOpen, setIsAddDialogOpen] = useState(false);
    const [isConfirmBulkDeleteOpen, setIsConfirmBulkDeleteOpen] = useState(false);
    const [subUrl, setSubUrl] = useState('');
    const [pasteToast, setPasteToast] = useState('');
    const [selectedIds, setSelectedIds] = useState<string[]>([]);
    const [isBulkOperating, setIsBulkOperating] = useState(false);
    const [isAddingSub, setIsAddingSub] = useState(false);
    const [addSubError, setAddSubError] = useState('');

    useEffect(() => {
        fetchNodes();
    }, [fetchNodes]);

    const isImportingRef = useRef(false);

    // Ctrl+V paste handler for URI import
    const handlePaste = useCallback(async (e: KeyboardEvent) => {
        if ((e.ctrlKey || e.metaKey) && (e.key === 'v' || e.key === 'V')) {
            // 1. Immediately prevent default to stop native paste or double trigger
            e.preventDefault();
            e.stopImmediatePropagation();

            // 2. Synchronous guard using ref
            if (isImportingRef.current) return;

            // Only intercept if no input is focused
            const active = document.activeElement;
            if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) return;

            try {
                isImportingRef.current = true;
                
                const text = await navigator.clipboard.readText();
                if (text && (text.startsWith('vmess://') || text.startsWith('vless://') ||
                    text.startsWith('ss://') || text.startsWith('trojan://'))) {
                    
                    const result = await addNodeFromUri(text);
                    if (result === 'duplicate') {
                        setPasteToast(t('proxies.nodeAlreadyExists'));
                    } else if (result) {
                        setPasteToast(t('proxies.importSuccess'));
                    } else {
                        setPasteToast(t('proxies.importFailure'));
                    }
                    setTimeout(() => setPasteToast(''), 2500);
                }
            } catch (err) {
                console.error('Clipboard import failed', err);
            } finally {
                isImportingRef.current = false;
            }
        }
    }, [addNodeFromUri, t]);

    useEffect(() => {
        window.addEventListener('keydown', handlePaste, true); // use capture phase
        return () => window.removeEventListener('keydown', handlePaste, true);
    }, [handlePaste]);

    const handleAddSub = async () => {
        if (!subUrl.trim() || isAddingSub) return;
        setIsAddingSub(true);
        setAddSubError('');
        try {
            await addSubscription(subUrl.trim());
            setSubUrl('');
            setIsAddDialogOpen(false);
            setPasteToast(t('proxies.addSubSuccess'));
            setTimeout(() => setPasteToast(''), 2500);
        } catch (e: unknown) {
            const message = String(e);
            setAddSubError(message);
            setPasteToast(`${t('proxies.addSubFailure')}: ${message}`);
            setTimeout(() => setPasteToast(''), 5000);
        } finally {
            setIsAddingSub(false);
        }
    };

    const handleSelectNode = (nodeId: string) => {
        selectNode(nodeId);
    };

    const handleDeleteNode = (e: React.MouseEvent, nodeId: string) => {
        e.stopPropagation();
        deleteNode(nodeId);
    };

    const toggleSelectNode = (nodeId: string) => {
        setSelectedIds(prev => 
            prev.includes(nodeId)
                ? prev.filter(id => id !== nodeId)
                : [...prev, nodeId]
        );
    };

    const toggleSelectAll = () => {
        if (selectedIds.length === nodes.length) {
            setSelectedIds([]);
        } else {
            setSelectedIds(nodes.map(n => n.id));
        }
    };

    const handleBulkPing = async () => {
        if (selectedIds.length === 0 || isBulkOperating) return;
        setIsBulkOperating(true);
        try {
            await pingNodes(selectedIds);
        } finally {
            setIsBulkOperating(false);
        }
    };

    const handleBulkDelete = async () => {
        if (selectedIds.length === 0 || isBulkOperating) return;
        setIsBulkOperating(true);
        try {
            await deleteNodes(selectedIds);
            setSelectedIds([]);
            setIsConfirmBulkDeleteOpen(false);
        } finally {
            setIsBulkOperating(false);
        }
    };

    const getEncryption = (node: Node) => {
        if (!node.config) return '-';
        return node.config.cipher || node.config.security || node.config.method || 'auto';
    };

    const getServerDisplay = (node: Node) => {
        if (!node.config?.server) return '-';
        return `${node.config.server}:${node.config.server_port || 443}`;
    };

    return (
        <div className="proxies-container animate-slide-up">
            <div className="proxies-header">
                <div className="header-left">
                    <h2 className="proxies-title">{t('proxies.title')} ({nodes.length})</h2>
                    <div className="view-toggle">
                        <button 
                            className={`view-btn ${proxiesViewMode === 'grid' ? 'active' : ''}`}
                            onClick={() => setProxiesViewMode('grid')}
                            title={t('proxies.viewGrid')}
                        >
                            <LayoutGrid size={18} />
                        </button>
                        <button 
                            className={`view-btn ${proxiesViewMode === 'list' ? 'active' : ''}`}
                            onClick={() => setProxiesViewMode('list')}
                            title={t('proxies.viewList')}
                        >
                            <List size={18} />
                        </button>
                    </div>
                </div>
                <div className="actions">
                    <button className="action-btn" onClick={() => setIsAddDialogOpen(true)}>
                        <Plus size={16} />
                        {t('proxies.addNode')}
                    </button>
                    <button className="action-btn primary" onClick={() => pingAll()}>
                        <Zap size={16} />
                        {t('proxies.pingAll')}
                    </button>
                </div>
            </div>

            {pasteToast && (
                <div className="paste-toast">{pasteToast}</div>
            )}

            <div className="paste-hint">
                <ClipboardPaste size={14} />
                <span>{t('proxies.pasteHint')}</span>
            </div>

            {isAddDialogOpen && (
                <div className="dialog-overlay" onClick={() => !isAddingSub && setIsAddDialogOpen(false)}>
                    <div className="dialog-content" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>{t('proxies.addDialogTitle')}</h3>
                            <button className="close-btn" onClick={() => setIsAddDialogOpen(false)} disabled={isAddingSub}>
                                <X size={20} />
                            </button>
                        </div>
                        <div className="dialog-body">
                            <input
                                type="text"
                                placeholder={t('proxies.addDialogPlaceholder')}
                                value={subUrl}
                                onChange={e => {
                                    setSubUrl(e.target.value);
                                    setAddSubError('');
                                }}
                                className="sub-input"
                                disabled={isAddingSub}
                                autoFocus
                            />
                            {addSubError && (
                                <div className="dialog-error" role="alert">
                                    {addSubError}
                                </div>
                            )}
                        </div>
                        <div className="dialog-footer">
                            <button className="btn-cancel" onClick={() => setIsAddDialogOpen(false)} disabled={isAddingSub}>
                                {t('proxies.cancel')}
                            </button>
                            <button className="btn-ok" onClick={handleAddSub} disabled={isAddingSub || !subUrl.trim()}>
                                {isAddingSub ? <Loader2 className="animate-spin" size={16} /> : t('proxies.confirm')}
                            </button>
                        </div>
                    </div>
                </div>
            )}

            {proxiesViewMode === 'grid' ? (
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
                                        title={t('proxies.deleteNode')}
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
                                    {t('proxies.ping')}
                                </button>
                            </div>
                        </div>
                    ))}
                </div>
            ) : (
                <div className="node-list-container">
                    <table className="node-table">
                        <thead>
                            <tr>
                                <th className="col-check">
                                    <input 
                                        type="checkbox" 
                                        checked={nodes.length > 0 && selectedIds.length === nodes.length}
                                        onChange={toggleSelectAll}
                                    />
                                </th>
                                <th className="col-status"></th>
                                <th className="col-name">{t('nav.proxies')}</th>
                                <th className="col-type">{t('rules.type')}</th>
                                <th className="col-encryption">{t('proxies.encryption')}</th>
                                <th className="col-server">{t('proxies.server')}</th>
                                <th className="col-delay">{t('traffic.time')}</th>
                                <th className="col-actions"></th>
                            </tr>
                        </thead>
                        <tbody>
                            {nodes.map(node => (
                                <tr 
                                    key={node.id}
                                    className={`node-row ${activeNodeId === node.id ? 'active' : ''} ${selectedIds.includes(node.id) ? 'selected' : ''}`}
                                    onClick={() => handleSelectNode(node.id)}
                                >
                                    <td className="col-check" onClick={e => e.stopPropagation()}>
                                        <input 
                                            type="checkbox" 
                                            checked={selectedIds.includes(node.id)}
                                            onChange={() => toggleSelectNode(node.id)}
                                        />
                                    </td>
                                    <td className="col-status">
                                        <div className={`status-dot ${activeNodeId === node.id ? 'active' : ''}`} />
                                    </td>
                                    <td className="col-name">
                                        <span className="node-name-text">{node.name}</span>
                                    </td>
                                    <td className="col-type">
                                        <span className="node-type-badge">{node.type}</span>
                                    </td>
                                    <td className="col-encryption">
                                        <span className="node-encryption-text">{getEncryption(node)}</span>
                                    </td>
                                    <td className="col-server">
                                        <span className="node-server-text">{getServerDisplay(node)}</span>
                                    </td>
                                    <td className="col-delay">
                                        <div className="delay-wrapper">
                                            <div
                                                className="delay-indicator-small"
                                                style={{ backgroundColor: getDelayColor(node.delay) }}
                                            />
                                            <span className="node-delay-text">{node.delay !== undefined ? `${node.delay} ms` : '-'}</span>
                                        </div>
                                    </td>
                                    <td className="col-actions" onClick={e => e.stopPropagation()}>
                                        <div className="row-actions">
                                            <button
                                                className="row-action-btn"
                                                onClick={() => testLatency(node.id)}
                                                title={t('proxies.ping')}
                                            >
                                                <Zap size={14} />
                                            </button>
                                            <button
                                                className="row-action-btn delete"
                                                onClick={(e) => handleDeleteNode(e, node.id)}
                                                title={t('proxies.deleteNode')}
                                            >
                                                <Trash2 size={14} />
                                            </button>
                                        </div>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}

            {nodes.length === 0 && (
                <div className="empty-nodes">
                    <p>{t('proxies.noNodes')}</p>
                    <p>{t('proxies.pasteHint')}</p>
                </div>
            )}

            {/* Bulk Actions Floating Bar */}
            {selectedIds.length > 0 && (
                <div className="bulk-actions-bar animate-slide-up">
                    <div className="bulk-info">
                        <span className="selected-count">
                            {t('proxies.selectedCount', { count: selectedIds.length })}
                        </span>
                    </div>
                    <div className="bulk-btns">
                        <button 
                            className="bulk-btn test" 
                            onClick={handleBulkPing}
                            disabled={isBulkOperating}
                        >
                            {isBulkOperating ? <Loader2 className="animate-spin" size={16} /> : <Zap size={16} />}
                            {t('proxies.testSelected')}
                        </button>
                        <button 
                            className="bulk-btn delete" 
                            onClick={() => setIsConfirmBulkDeleteOpen(true)}
                            disabled={isBulkOperating}
                        >
                            <Trash2 size={16} />
                            {t('proxies.deleteSelected')}
                        </button>
                        <button className="bulk-btn cancel" onClick={() => setSelectedIds([])}>
                            <X size={16} />
                            {t('proxies.cancel')}
                        </button>
                    </div>
                </div>
            )}

            {/* Confirm Bulk Delete Dialog */}
            {isConfirmBulkDeleteOpen && (
                <div className="dialog-overlay" onClick={() => setIsConfirmBulkDeleteOpen(false)}>
                    <div className="dialog-content confirm-dialog" onClick={e => e.stopPropagation()}>
                        <div className="confirm-icon">
                            <AlertTriangle size={48} color="var(--color-danger)" />
                        </div>
                        <h3>{t('proxies.confirmDeleteBulk', { count: selectedIds.length })}</h3>
                        <p className="warning-text">{t('proxies.deleteWarning')}</p>
                        <div className="dialog-footer">
                            <button className="btn-cancel" onClick={() => setIsConfirmBulkDeleteOpen(false)}>
                                {t('proxies.cancel')}
                            </button>
                            <button className="btn-ok danger" onClick={handleBulkDelete} disabled={isBulkOperating}>
                                {isBulkOperating ? <Loader2 className="animate-spin" size={16} /> : t('rules.confirm')}
                            </button>
                        </div>
                    </div>
                </div>
            )}
        </div>
    );
}

function getDelayColor(delay?: number) {
    if (delay === undefined || delay === -1) return 'var(--text-muted)';
    if (delay < 100) return 'var(--color-success)';
    if (delay < 200) return 'var(--color-warning)';
    return 'var(--color-danger)';
}

