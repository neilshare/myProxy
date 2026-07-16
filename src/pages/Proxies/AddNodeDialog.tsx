import React, { useState, useEffect, useRef } from 'react';
import { X, ClipboardPaste, Loader2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

interface AddNodeDialogProps {
    isOpen: boolean;
    onClose: () => void;
    onConfirm: (url: string) => Promise<void>;
    isSubmitting: boolean;
    error: string;
    setError: (error: string) => void;
}

export const AddNodeDialog: React.FC<AddNodeDialogProps> = ({
    isOpen,
    onClose,
    onConfirm,
    isSubmitting,
    error,
    setError
}) => {
    const { t } = useTranslation();
    const [inputContent, setInputContent] = useState('');
    const textareaRef = useRef<HTMLTextAreaElement>(null);

    useEffect(() => {
        if (isOpen) {
            // Focus textarea when dialog opens
            const timeout = window.setTimeout(() => {
                textareaRef.current?.focus();
            }, 50);
            return () => window.clearTimeout(timeout);
        }
    }, [isOpen]);

    useEffect(() => {
        const handleGlobalPaste = (e: ClipboardEvent) => {
            if (!isOpen) return;
            
            // If already focused on textarea, let native paste handle it
            if (document.activeElement === textareaRef.current) return;
            
            const text = e.clipboardData?.getData('text');
            if (text) {
                e.preventDefault();
                setInputContent(prev => prev + (prev ? '\n' : '') + text);
                setError('');
                textareaRef.current?.focus();
            }
        };

        if (isOpen) {
            window.addEventListener('paste', handleGlobalPaste);
        }
        
        return () => {
            window.removeEventListener('paste', handleGlobalPaste);
        };
    }, [isOpen, setError]);

    const handleClose = () => {
        if (isSubmitting) return;
        setInputContent('');
        setError('');
        onClose();
    };

    const handleConfirm = async () => {
        if (!inputContent.trim() || isSubmitting) return;
        await onConfirm(inputContent.trim());
        setInputContent('');
    };

    const handlePaste = async () => {
        try {
            const text = await navigator.clipboard.readText();
            if (text) {
                setInputContent(text);
                setError('');
            }
        } catch (err) {
            console.error('Failed to read clipboard', err);
        }
    };

    const handleKeyDown = (e: React.KeyboardEvent) => {
        if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
            e.preventDefault();
            handleConfirm();
        }
        if (e.key === 'Escape') {
            handleClose();
        }
    };

    if (!isOpen) return null;

    return (
        <div className="dialog-overlay" onClick={handleClose}>
            <div className="dialog-content add-node-dialog" onClick={e => e.stopPropagation()}>
                <div className="dialog-header">
                    <h3>{t('proxies.addDialogTitle')}</h3>
                    <button className="close-btn" onClick={handleClose} disabled={isSubmitting}>
                        <X size={20} />
                    </button>
                </div>
                <div className="dialog-body">
                    <div className="input-wrapper">
                        <textarea
                            ref={textareaRef}
                            placeholder={t('proxies.addDialogPlaceholder')}
                            value={inputContent}
                            onChange={e => {
                                setInputContent(e.target.value);
                                setError('');
                            }}
                            onKeyDown={handleKeyDown}
                            className="sub-textarea"
                            disabled={isSubmitting}
                        />
                        <button 
                            className="paste-icon-btn" 
                            onClick={handlePaste}
                            title={t('proxies.pasteHint')}
                            disabled={isSubmitting}
                        >
                            <ClipboardPaste size={18} />
                        </button>
                    </div>
                    {error && (
                        <div className="dialog-error" role="alert">
                            {error}
                        </div>
                    )}
                    <p className="input-hint">
                        {t('proxies.pasteHint')}
                    </p>
                </div>
                <div className="dialog-footer">
                    <button className="btn-cancel" onClick={handleClose} disabled={isSubmitting}>
                        {t('proxies.cancel')}
                    </button>
                    <button className="btn-ok" onClick={handleConfirm} disabled={isSubmitting || !inputContent.trim()}>
                        {isSubmitting ? <Loader2 className="animate-spin" size={16} /> : t('proxies.confirm')}
                    </button>
                </div>
            </div>
        </div>
    );
};
