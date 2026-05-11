import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useSettingsStore } from '../../store/settingsStore';
import type { Theme } from '../../store/settingsStore';
import { FileEdit, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import './Settings.css';

export default function Settings() {
    const { t } = useTranslation();
    const { theme, language, setTheme, setLanguage } = useSettingsStore();
    const [isConfigOpen, setIsConfigOpen] = useState(false);
    const [configText, setConfigText] = useState('');

    const openConfigEditor = async () => {
        try {
            const currentConfig = await invoke('get_config');
            setConfigText(JSON.stringify(currentConfig, null, 2));
            setIsConfigOpen(true);
        } catch (e) {
            console.error('Failed to load config', e);
        }
    };

    const saveConfigEditor = async () => {
        try {
            const parsed = JSON.parse(configText);
            await invoke('save_config', { config: parsed });
            setIsConfigOpen(false);
            console.log('Config saved');
        } catch (e) {
            console.error('Failed to save config or invalid JSON', e);
            alert('Invalid JSON structure');
        }
    };

    return (
        <div className="settings-container animate-slide-up">
            <h1>{t('settings.title')}</h1>

            <div className="settings-section">
                <h2>{t('settings.appearance')}</h2>
                <div className="setting-item">
                    <label>{t('settings.theme')}</label>
                    <select value={theme} onChange={(e) => setTheme(e.target.value as Theme)}>
                        <option value="dark">{t('settings.themeDark')}</option>
                        <option value="light">{t('settings.themeLight')}</option>
                        <option value="system">{t('settings.themeSystem')}</option>
                    </select>
                </div>

                <div className="setting-item">
                    <label>{t('settings.language')}</label>
                    <select value={language} onChange={(e) => setLanguage(e.target.value)}>
                        <option value="zh-CN">简体中文</option>
                        <option value="en-US">English</option>
                    </select>
                </div>

                <div className="setting-item checkbox">
                    <label>
                        <input
                            type="checkbox"
                            checked={useSettingsStore(s => s.autoStart)}
                            onChange={e => useSettingsStore.getState().setAutoStart(e.target.checked)}
                        />
                        {t('settings.autoStart')}
                    </label>
                </div>

                <div className="setting-item">
                    <label>流量图表刷新频率 (Tick Rate)</label>
                    <div style={{ display: 'flex', alignItems: 'center', gap: '12px', flex: 1, justifyContent: 'flex-end' }}>
                        <input
                            type="range"
                            min="10"
                            max="1000"
                            step="10"
                            value={useSettingsStore(s => s.trafficTickRate)}
                            onChange={e => useSettingsStore.getState().setTrafficTickRate(Number(e.target.value))}
                            style={{ flex: 1, maxWidth: '200px' }}
                        />
                        <span style={{ fontSize: '14px', color: 'var(--text-muted)', width: '48px', textAlign: 'right' }}>
                            {useSettingsStore(s => s.trafficTickRate)}ms
                        </span>
                    </div>
                </div>
            </div>

            <div className="settings-section">
                <h2>{t('settings.proxy')}</h2>
                <div className="setting-item">
                    <label>{t('settings.remoteDns')}</label>
                    <input
                        type="text"
                        value={useSettingsStore(s => s.dnsRemote)}
                        onChange={e => useSettingsStore.getState().setDnsRemote(e.target.value)}
                    />
                </div>
                <div className="setting-item">
                    <label>{t('settings.localDns')}</label>
                    <input
                        type="text"
                        value={useSettingsStore(s => s.dnsLocal)}
                        onChange={e => useSettingsStore.getState().setDnsLocal(e.target.value)}
                    />
                </div>
                <div className="setting-item">
                    <label>{t('settings.socksPort')}</label>
                    <input
                        type="number"
                        value={useSettingsStore(s => s.socksPort)}
                        onChange={e => useSettingsStore.getState().setSocksPort(Number(e.target.value))}
                    />
                </div>
                <div className="setting-item">
                    <label>{t('settings.mixedPort')}</label>
                    <input
                        type="number"
                        value={useSettingsStore(s => s.mixedPort)}
                        onChange={e => useSettingsStore.getState().setMixedPort(Number(e.target.value))}
                    />
                </div>
                <div className="setting-item checkbox">
                    <label>
                        <input
                            type="checkbox"
                            checked={useSettingsStore(s => s.allowLan)}
                            onChange={e => useSettingsStore.getState().setAllowLan(e.target.checked)}
                        />
                        {t('settings.allowLan')}
                    </label>
                </div>
            </div>

            <div className="settings-section">
                <h2>{t('settings.advanced')}</h2>
                <div className="setting-item">
                    <label>{t('settings.rawConfig')}</label>
                    <button className="action-btn" onClick={openConfigEditor}>
                        <FileEdit size={16} />
                        {t('settings.viewEditConfig')}
                    </button>
                </div>
            </div>

            <div className="settings-actions">
                <button className="btn-save">{t('settings.saveConfig')}</button>
            </div>

            {isConfigOpen && (
                <div className="dialog-overlay" onClick={() => setIsConfigOpen(false)}>
                    <div className="dialog-content large-dialog" onClick={e => e.stopPropagation()}>
                        <div className="dialog-header">
                            <h3>Edit Raw Configuration</h3>
                            <button className="close-btn" onClick={() => setIsConfigOpen(false)}>
                                <X size={20} />
                            </button>
                        </div>
                        <div className="dialog-body" style={{ flex: 1, minHeight: 0 }}>
                            <textarea
                                value={configText}
                                onChange={(e) => setConfigText(e.target.value)}
                                className="code-editor"
                                spellCheck="false"
                            />
                        </div>
                        <div className="dialog-footer">
                            <button className="btn-cancel" onClick={() => setIsConfigOpen(false)}>Cancel</button>
                            <button className="btn-ok" onClick={saveConfigEditor}>Save Config</button>
                        </div>
                    </div>
                </div>
            )}
        </div>
    );
}
