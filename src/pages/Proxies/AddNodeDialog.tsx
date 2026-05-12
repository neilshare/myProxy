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
            setInputContent('');
            setError('');
            // Focus textarea when dialog opens
            setTimeout(() => {
                textareaRef.current?.focus();
            }, 50);
        }
    }, [isOpen, setError]);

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
            window.addEventListener('paste', handleGlobalPaste as any);
        }
        
        return () => {
            window.removeEventListener('paste', handleGlobalPaste as any);
        };
    }, [isOpen, setError]);


    const handleConfirm = async () => {
        if (!inputContent.trim() || isSubmitting) return;
        await onConfirm(inputContent.trim());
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
            onClose();
        }
    };

    if (!isOpen) return null;

    return (
        <div className="dialog-overlay" onClick={() => !isSubmitting && onClose()}>
            <div className="dialog-content add-node-dialog" onClick={e => e.stopPropagation()}>
                <div className="dialog-header">
                    <h3>{t('proxies.addDialogTitle')}</h3>
                    <button className="close-btn" onClick={onClose} disabled={isSubmitting}>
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
                    <button className="btn-cancel" onClick={onClose} disabled={isSubmitting}>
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
