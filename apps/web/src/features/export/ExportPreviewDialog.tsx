import { useEffect, useRef, useState } from 'react';
import { Button, CodeBlock, Dialog, Input, Tabs } from '@asv/ui';
import type { ExportFormat, ExportPreview } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import { useI18n } from '../../i18n';
import './export.css';

export interface ExportPreviewDialogProps {
  open: boolean;
  sessionId?: string;
  session_id?: string;
  client: Pick<SessionViewerClient, 'previewExport' | 'exportSession'>;
  onClose: () => void;
  onExported?: () => void;
}

export function ExportPreviewDialog({ open, sessionId, session_id, client, onClose, onExported }: ExportPreviewDialogProps): React.JSX.Element | null {
  const { t } = useI18n();
  const resolvedSessionId = sessionId ?? session_id ?? '';
  const [format, setFormat] = useState<ExportFormat>('json');
  const [destination, setDestination] = useState('');
  const [preview, setPreview] = useState<ExportPreview | null>(null);
  const [loading, setLoading] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const requestId = useRef(0);

  useEffect(() => {
    if (!open) return;
    const id = requestId.current + 1;
    requestId.current = id;
    setLoading(true);
    setPreview(null);
    setError(null);
    void client.previewExport({ session_id: resolvedSessionId, format, confirmed: false }).then((result) => {
      if (requestId.current !== id) return;
      setPreview(result);
      setLoading(false);
    }).catch((reason: unknown) => {
      if (requestId.current !== id) return;
      setError(reason instanceof Error ? reason.message : t('unablePreviewExport'));
      setLoading(false);
    });
  }, [client, format, open, resolvedSessionId, t]);

  const confirmExport = async (): Promise<void> => {
    if (!preview || loading || exporting) return;
    setExporting(true);
    setError(null);
    try {
      const params = destination.trim() ? { session_id: resolvedSessionId, format, destination: destination.trim(), confirmed: true as const } : { session_id: resolvedSessionId, format, confirmed: true as const };
      await client.exportSession(params);
      onExported?.();
      onClose();
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : t('unableExportSession'));
    } finally {
      setExporting(false);
    }
  };

  return <Dialog open={open} title={t('exportDialogTitle')} onClose={onClose} className="asv-export-dialog" footer={<><Button variant="ghost" onClick={onClose}>{t('cancel')}</Button><Button variant="primary" disabled={loading || !preview || exporting} loading={exporting} onClick={() => { void confirmExport(); }}>{t('confirmExport')}</Button></>}>
    <div className="asv-export-content">
      <Tabs items={[{ id: 'json', label: 'JSON' }, { id: 'markdown', label: 'Markdown' }]} value={format} onChange={(value) => setFormat(value as ExportFormat)} />
      {loading ? <p className="asv-export-status" role="status">{t('preparingPreview')}</p> : null}
      {error ? <p className="asv-export-error" role="alert">{error}</p> : null}
      {preview ? <>
        <div className="asv-export-meta"><span className="asv-export-pill">{t('redactedCount', { count: preview.redacted_count.toLocaleString() })}</span><span>{t('formatLabel', { format: preview.format.toUpperCase() })}</span></div>
        <div className="asv-export-warning" role="alert"><strong>{t('manualReviewTitle')}</strong><span>{t('manualReviewBody')} {preview.warnings.join(' ')}</span></div>
        <CodeBlock code={preview.content} language={preview.format} />
        <div className="asv-export-destination"><label htmlFor="asv-export-destination">{t('destinationOptional')}</label><Input id="asv-export-destination" value={destination} onChange={(event) => setDestination(event.target.value)} placeholder={t('destinationPlaceholder')} /></div>
      </> : null}
    </div>
  </Dialog>;
}
