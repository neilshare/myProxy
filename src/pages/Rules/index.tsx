import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useRuleStore, type RouteRule, type RuleSubscription } from '../../store/ruleStore';
import { useProxyStore } from '../../store/proxyStore';
import { Plus, X, Globe, RefreshCcw, Eye, Loader2, Trash2 } from 'lucide-react';
import { Prism as SyntaxHighlighter } from 'react-syntax-highlighter';
import { vscDarkPlus } from 'react-syntax-highlighter/dist/esm/styles/prism';
import './Rules.css';

export default function Rules() {
    const { t } = useTranslation();
    const { 
        rules, 
        ruleSubscriptions, 
        routingSettings,
        fetchRules, 
        saveRules, 
        saveRuleSubscriptions, 
        saveRoutingSettings,
        refreshSubscription, 
        getRuleContent 
    } = useRuleStore();
    const { globalProxy, toggleGlobalProxy } = useProxyStore();
    const [isAddDialogOpen, setIsAddDialogOpen] = useState<'rule' | 'sub' | null>(null);
    const [previewContent, setPreviewContent] = useState<string | null>(null);
    const [isRefreshing, setIsRefreshing] = useState<string | null>(null); // tag

    // Rule Form state
    const [newType, setNewType] = useState('domain_suffix');
    const [newMatch, setNewMatch] = useState('');
    const [newPolicy, setNewPolicy] = useState('proxy');

    // Sub Form state
    const [newSubUrl, setNewSubUrl] = useState('');
    const [newSubTag, setNewSubTag] = useState('');

    useEffect(() => {
        fetchRules();
    }, [fetchRules]);

    const handleAddRule = async () => {
        if (!newMatch.trim()) return;
        const newRule: RouteRule = {
            id: Date.now().toString(),
            type: newType,
            match: newMatch.trim(),
            policy: newPolicy.toLowerCase(),
        };
        await saveRules([...rules, newRule]);
        setNewMatch('');
        setIsAddDialogOpen(null);
    };

    const handleAddSub = async () => {
        if (!newSubUrl.trim()) return;
        const newSub: RuleSubscription = {
            id: Date.now().toString(),
            tag: newSubTag.trim() || 'Remote Rule',
            url: newSubUrl.trim(),
            policy: 'proxy', // Default to proxy for remote rules
            enabled: true,
        };
        await saveRuleSubscriptions([...ruleSubscriptions, newSub]);
        setNewSubUrl('');
        setNewSubTag('');
        setIsAddDialogOpen(null);
    };

    const handleDeleteRule = async (id: string) => {
        await saveRules(rules.filter(r => r.id !== id));
    };

    const handleDeleteSub = async (id: string) => {
        await saveRuleSubscriptions(ruleSubscriptions.filter(s => s.id !== id));
    };

    const handleRefresh = async (tag: string, url: string) => {
        setIsRefreshing(tag);
        try {
            await refreshSubscription(tag, url);
        } catch (e) {
            console.error(e);
        } finally {
            setIsRefreshing(null);
        }
    };

    const handleViewContent = async (url: string) => {
        const content = await getRuleContent(url);
        setPreviewContent(content);
    };

    return (
        <div className="rules-container animate-fade-in">
            <div className="rules-header">
                <h1>{t('rules.title')}</h1>
                <div className="header-actions">
                    <div className="switch-container">
                        <span className="switch-label-text">{t('rules.globalProxy')}</span>
                        <label className="glass-switch">
                            <input 
                                type="checkbox" 
                                checked={globalProxy} 
                                onChange={(e) => toggleGlobalProxy(e.target.checked)} 
                                aria-label={t('rules.globalProxy')}
                            />
                            <span className="glass-slider"></span>
                        </label>
                    </div>
                    <button className="add-rule-btn secondary" onClick={() => setIsAddDialogOpen('sub')}>
                        <Globe size={16} />
                        {t('rules.addRuleSub')}
                    </button>
                    <button className="add-rule-btn" onClick={() => setIsAddDialogOpen('rule')}>
                        <Plus size={16} />
                        {t('rules.addRule')}
                    </button>
                </div>
            </div>
            {/* Quick Configuration Section */}
            <div className="section-title">{t('rules.quickConfig')}</div>
            <div className="quick-config-card glass-panel">
                <div className="config-item">
                    <div className="config-info">
                        <span className="config-name">{t('rules.bypassCn')}</span>
                        <span className="config-desc">绕过中国大陆流量 (GeoIP/GeoSite CN)</span>
                    </div>
                    <label className="glass-switch">
                        <input 
                            type="checkbox" 
                            checked={routingSettings.bypass_cn} 
                            onChange={(e) => saveRoutingSettings({ ...routingSettings, bypass_cn: e.target.checked })} 
                        />
                        <span className="glass-slider"></span>
                    </label>
                </div>
                <div className="config-item">
                    <div className="config-info">
                        <span className="config-name">{t('rules.bypassLan')}</span>
                        <span className="config-desc">绕过局域网地址 (Private IPs)</span>
                    </div>
                    <label className="glass-switch">
                        <input 
                            type="checkbox" 
                            checked={routingSettings.bypass_lan} 
                            onChange={(e) => saveRoutingSettings({ ...routingSettings, bypass_lan: e.target.checked })} 
                        />
                        <span className="glass-slider"></span>
                    </label>
                </div>
                <div className="config-item">
                    <div className="config-info">
                        <span className="config-name">{t('rules.chinaDns')}</span>
                        <span className="config-desc">国内域名直接解析 (Avoid DNS Leaks)</span>
                    </div>
                    <label className="glass-switch">
                        <input 
                            type="checkbox" 
                            checked={routingSettings.china_dns} 
                            onChange={(e) => saveRoutingSettings({ ...routingSettings, china_dns: e.target.checked })} 
                        />
                        <span className="glass-slider"></span>
                    </label>
                </div>
            </div>

            <div style={{ height: '20px' }}></div>

            {/* Rule Subscriptions Section */}
            <div className="section-title">{t('rules.ruleSubscriptions')}</div>
            <div className="rules-list sub-list">
                {ruleSubscriptions && ruleSubscriptions.map(sub => (
                    <div key={sub.id} className="rule-row">
                        <span className="rule-type">REMOTE</span>
                        <div className="rule-info-box">
                            <span className="rule-tag-label">{sub.tag}</span>
                            <span className="rule-url-hint">{sub.url}</span>
                        </div>
                        <span className={`rule-policy ${sub.policy?.toLowerCase() || 'proxy'}`}>{(sub.policy || 'PROXY').toUpperCase()}</span>
                        <div className="rule-actions horizontal">
                            <button
                                className="icon-btn"
                                onClick={() => handleRefresh(sub.tag, sub.url)}
                                title="Update"
                                disabled={isRefreshing === sub.tag}
                            >
                                {isRefreshing === sub.tag ? <Loader2 size={16} className="animate-spin" /> : <RefreshCcw size={16} />}
                            </button>
                            <button
                                className="icon-btn"
                                onClick={() => handleViewContent(sub.url)}
                                title={t('rules.previewTitle')}
                            >
                                <Eye size={16} />
                            </button>
                            <button
                                className="icon-btn danger"
                                onClick={() => handleDeleteSub(sub.id)}
                                title={t('rules.delete')}
                            >
                                <Trash2 size={16} />
                            </button>
                        </div>
                    </div>
                ))}
                {ruleSubscriptions.length === 0 && <div className="empty-state">{t('rules.noSubs')}</div>}
            </div>

            <div className="section-title" style={{ marginTop: '20px' }}>{t('rules.customRules')}</div>
            <div className="rules-list">
                <div className="rule-table-header">
                    <span>{t('rules.type')}</span>
                    <span>{t('rules.match')}</span>
                    <span>{t('rules.policy')}</span>
                    <span>{t('rules.actions')}</span>
                </div>
                {rules && rules.map(rule => (
                    <div key={rule.id} className="rule-row">
                        <span className="rule-type">{rule.type.toUpperCase()}</span>
                        <span className="rule-match">{rule.match || 'All requests'}</span>
                        <span className={`rule-policy ${rule.policy.toLowerCase()}`}>{rule.policy.toUpperCase()}</span>
                        <div className="rule-actions">
                            <button
                                className="icon-btn danger"
                                onClick={() => handleDeleteRule(rule.id)}
                                title={t('rules.delete')}
                            >
                                <Trash2 size={16} />
                            </button>
                        </div>
                    </div>
                ))}
                {(!rules || rules.length === 0) && (
                    <div className="empty-state">
                        {t('rules.noRules')}
                    </div>
                )}
            </div>

            {/* Dialogs */}
            {isAddDialogOpen === 'rule' && (
                <div className="dialog-overlay" onClick={() => setIsAddDialogOpen(null)}>
                    <div className="dialog-content" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>{t('rules.addCustomRule')}</h3>
                            <button className="close-btn" onClick={() => setIsAddDialogOpen(null)}><X size={20} /></button>
                        </div>
                        <div className="dialog-body" style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
                            <select value={newType} onChange={e => setNewType(e.target.value)} className="sub-input">
                                <option value="domain_suffix">Domain Suffix</option>
                                <option value="domain_keyword">Domain Keyword</option>
                                <option value="geosite">Geosite</option>
                                <option value="geoip">GeoIP</option>
                                <option value="ip_cidr">IP CIDR</option>
                            </select>
                            <input type="text" placeholder={t('rules.matchValue')} value={newMatch} onChange={e => setNewMatch(e.target.value)} className="sub-input" />
                            <select value={newPolicy} onChange={e => setNewPolicy(e.target.value)} className="sub-input">
                                <option value="proxy">Proxy</option>
                                <option value="direct">Direct</option>
                                <option value="block">Block</option>
                            </select>
                        </div>
                        <div className="dialog-footer">
                            <button className="btn-cancel" onClick={() => setIsAddDialogOpen(null)}>{t('rules.cancel')}</button>
                            <button className="btn-ok" onClick={handleAddRule}>{t('rules.confirm')}</button>
                        </div>
                    </div>
                </div>
            )}

            {isAddDialogOpen === 'sub' && (
                <div className="dialog-overlay" onClick={() => setIsAddDialogOpen(null)}>
                    <div className="dialog-content" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>{t('rules.addRuleSub')}</h3>
                            <button className="close-btn" onClick={() => setIsAddDialogOpen(null)}><X size={20} /></button>
                        </div>
                        <div className="dialog-body" style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
                            <input type="text" placeholder="Tag (e.g. ad-block)" value={newSubTag} onChange={e => setNewSubTag(e.target.value)} className="sub-input" />
                            <input type="text" placeholder="SRS URL (https://...)" value={newSubUrl} onChange={e => setNewSubUrl(e.target.value)} className="sub-input" />
                        </div>
                        <div className="dialog-footer">
                            <button className="btn-cancel" onClick={() => setIsAddDialogOpen(null)}>{t('rules.cancel')}</button>
                            <button className="btn-ok" onClick={handleAddSub}>{t('rules.confirm')}</button>
                        </div>
                    </div>
                </div>
            )}

            {/* Preview Dialog */}
            {previewContent !== null && (
                <div className="dialog-overlay" onClick={() => setPreviewContent(null)}>
                    <div className="dialog-content large-modal" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>{t('rules.previewTitle')}</h3>
                            <button className="close-btn" onClick={() => setPreviewContent(null)}><X size={20} /></button>
                        </div>
                        <div className="dialog-body preview-body">
                            <SyntaxHighlighter
                                language={previewContent.trim().startsWith('{') ? 'json' : 'text'}
                                style={vscDarkPlus}
                                customStyle={{
                                    margin: 0,
                                    height: '100%',
                                    borderRadius: 0,
                                    fontSize: '13px'
                                }}
                            >
                                {previewContent}
                            </SyntaxHighlighter>
                        </div>
                        <div className="dialog-footer">
                            <button className="btn-ok" onClick={() => setPreviewContent(null)}>{t('rules.close')}</button>
                        </div>
                    </div>
                </div>
            )}
        </div>
    );
}


