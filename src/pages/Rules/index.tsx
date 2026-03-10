import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useRuleStore, type RouteRule } from '../../store/ruleStore';
import { Plus, X } from 'lucide-react';
import './Rules.css';

export default function Rules() {
    const { t } = useTranslation();
    const { rules, fetchRules, saveRules } = useRuleStore();
    const [isAddDialogOpen, setIsAddDialogOpen] = useState(false);

    // Form state
    const [newType, setNewType] = useState('domain_suffix');
    const [newMatch, setNewMatch] = useState('');
    const [newPolicy, setNewPolicy] = useState('proxy');

    useEffect(() => {
        fetchRules();
    }, [fetchRules]);

    const handleAddRule = async () => {
        if (!newMatch.trim()) return;

        const newRule: RouteRule = {
            id: Date.now().toString(), // Simple stable ID
            type: newType,
            match: newMatch.trim(),
            policy: newPolicy.toLowerCase(),
        };

        await saveRules([...rules, newRule]);

        setNewMatch('');
        setIsAddDialogOpen(false);
    };

    const handleDelete = async (id: string) => {
        const updatedRules = rules.filter(r => r.id !== id);
        await saveRules(updatedRules);
    };

    return (
        <div className="rules-container animate-fade-in">
            <div className="rules-header">
                <h1>{t('rules.title')}</h1>
                <button className="add-rule-btn" onClick={() => setIsAddDialogOpen(true)}>
                    <Plus size={16} />
                    {t('rules.addRule')}
                </button>
            </div>

            {isAddDialogOpen && (
                <div className="dialog-overlay" onClick={() => setIsAddDialogOpen(false)}>
                    <div className="dialog-content" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>{t('rules.addCustomRule')}</h3>
                            <button className="close-btn" onClick={() => setIsAddDialogOpen(false)}>
                                <X size={20} />
                            </button>
                        </div>
                        <div className="dialog-body" style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
                            <select
                                value={newType}
                                onChange={e => setNewType(e.target.value)}
                                className="sub-input"
                            >
                                <option value="domain_suffix">Domain Suffix (域名后缀)</option>
                                <option value="domain_keyword">Domain Keyword (域名关键字)</option>
                                <option value="geosite">Geosite (地理站点)</option>
                                <option value="geoip">GeoIP (地理IP)</option>
                                <option value="ip_cidr">IP CIDR (IP网段)</option>
                            </select>
                            <input
                                type="text"
                                placeholder="Match value (e.g. google.com, cn...)"
                                value={newMatch}
                                onChange={e => setNewMatch(e.target.value)}
                                className="sub-input"
                            />
                            <select
                                value={newPolicy}
                                onChange={e => setNewPolicy(e.target.value)}
                                className="sub-input"
                            >
                                <option value="proxy">Proxy (代理)</option>
                                <option value="direct">Direct (直连)</option>
                                <option value="block">Block (拦截)</option>
                            </select>
                        </div>
                        <div className="dialog-footer">
                            <button className="btn-cancel" onClick={() => setIsAddDialogOpen(false)}>{t('rules.cancel')}</button>
                            <button className="btn-ok" onClick={handleAddRule}>{t('rules.confirm')}</button>
                        </div>
                    </div>
                </div>
            )}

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
                            <button className="danger" onClick={() => handleDelete(rule.id)}>{t('rules.delete')}</button>
                        </div>
                    </div>
                ))}
                {(!rules || rules.length === 0) && (
                    <div style={{ textAlign: 'center', padding: '2rem', color: 'var(--text-muted)' }}>
                        {t('rules.noRules')}
                    </div>
                )}
            </div>
        </div>
    );
}
