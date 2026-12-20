import { useEffect, useRef, useState } from 'react';
import {
  CheckCircle2,
  Download,
  ExternalLink,
  FolderOpen,
  Loader2,
  ShieldCheck,
  Sparkles,
  X,
} from 'lucide-react';
import { api, formatBytes } from '../lib/tauri';
import type { UpdateCheckResult, UpdateDownloadResult, UpdateProgress } from '../types/api';

interface UpdateDialogProps {
  update: UpdateCheckResult | null;
  onClose: () => void;
  onIgnoreVersion: (version: string) => void;
  notify: (kind: 'info' | 'success' | 'error', text: string) => void;
}

export function UpdateDialog({
  update,
  onClose,
  onIgnoreVersion,
  notify,
}: UpdateDialogProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const [downloaded, setDownloaded] = useState<UpdateDownloadResult | null>(null);

  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;
    if (update && !dlg.open) {
      setDownloaded(null);
      setProgress(null);
      dlg.showModal();
    } else if (!update && dlg.open) {
      dlg.close();
    }
  }, [update]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    api
      .onUpdateProgress((p) => setProgress(p))
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  if (!update) {
    return <dialog ref={dialogRef} className="apple-dialog" aria-hidden="true" />;
  }

  const isAndroid = update.platform === 'android';

  async function handleDownload() {
    if (!update) return;
    setDownloading(true);
    setProgress(null);
    setDownloaded(null);
    try {
      const result = await api.downloadUpdatePackage(update);
      setDownloaded(result);
      notify(
        'success',
        result.verified
          ? `安装包已下载并通过 SHA-256 校验`
          : `安装包已下载完成：${result.fileName}`,
      );
      if (isAndroid) {
        await api.installUpdatePackage(result.localPath);
      }
    } catch (err) {
      notify('error', String(err));
    } finally {
      setDownloading(false);
    }
  }

  async function handleInstall() {
    if (!downloaded) return;
    try {
      await api.installUpdatePackage(downloaded.localPath);
    } catch (err) {
      notify('error', String(err));
    }
  }

  return (
    <dialog
      ref={dialogRef}
      className="apple-dialog"
      aria-labelledby="update-dialog-title"
      {...({ closedby: 'any' } as Record<string, unknown>)}
      onClose={() => {
        if (dialogRef.current) dialogRef.current.returnValue = '';
        onClose();
      }}
    >
      <div className="dialog-head">
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <Sparkles size={18} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
          <h1 id="update-dialog-title">发现新版本 v{update.latestVersion}</h1>
        </div>
        <button
          type="button"
          className="icon-btn"
          aria-label="关闭更新窗口"
          onClick={onClose}
        >
          <X size={18} aria-hidden="true" />
        </button>
      </div>

      <div className="dialog-body">
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, alignItems: 'center' }}>
          <span className="pill-tag pill-neutral tabular-nums">
            当前 v{update.currentVersion} → 最新 v{update.latestVersion}
          </span>
          <span className="pill-tag pill-owned">
            {update.source === 'r2' ? 'Cloudflare R2 加速源' : 'GitHub Release'}
          </span>
          {update.sizeBytes > 0 && (
            <span className="pill-tag pill-neutral tabular-nums">
              {formatBytes(update.sizeBytes)}
            </span>
          )}
        </div>

        <div
          style={{
            background: 'var(--bg-canvas)',
            border: '1px solid var(--separator)',
            borderRadius: 12,
            padding: '12px 13px',
            maxHeight: 200,
            overflowY: 'auto',
            fontSize: 13,
            whiteSpace: 'pre-wrap',
            lineHeight: 1.55,
          }}
        >
          {update.releaseNotes?.trim() || '包含性能优化与功能改进，建议更新体验。'}
        </div>

        {update.sha256 && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 11.5, color: 'var(--label-secondary)' }}>
            <ShieldCheck size={14} style={{ color: 'var(--apple-green)', flex: '0 0 auto' }} aria-hidden="true" />
            <span>下载后将自动校验文件大小与 SHA-256 完整性</span>
          </div>
        )}

        {downloading && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 5 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12, color: 'var(--label-secondary)' }}>
              <span>正在安全下载更新包…</span>
              <span className="tabular-nums">
                {progress ? formatBytes(progress.downloaded) : '准备中'}
                {progress?.percent != null ? ` (${progress.percent}%)` : ''}
              </span>
            </div>
            <div className="progress-track">
              <div className="progress-fill" style={{ width: `${progress?.percent ?? 18}%` }} />
            </div>
          </div>
        )}

        {downloaded && (
          <div
            style={{
              padding: '11px 12px',
              borderRadius: 12,
              background: 'var(--apple-green-soft)',
              display: 'flex',
              flexDirection: 'column',
              gap: 8,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: 7, fontSize: 12.5, fontWeight: 600, color: 'var(--apple-green)' }}>
              <CheckCircle2 size={15} aria-hidden="true" />
              <span>
                {downloaded.verified ? 'SHA-256 校验通过，' : ''}
                {downloaded.fileName}（{formatBytes(downloaded.sizeBytes)}）
              </span>
            </div>
            <div style={{ display: 'flex', gap: 8 }}>
              <button
                type="button"
                className="btn-primary"
                style={{ flex: 1, fontSize: 12.5, padding: '6px 10px' }}
                onClick={handleInstall}
              >
                {isAndroid ? '调起系统安装器' : '立即运行新版'}
              </button>
              {!isAndroid && (
                <button
                  type="button"
                  className="btn-subtle"
                  style={{ flex: 1, fontSize: 12.5, padding: '6px 10px' }}
                  onClick={() =>
                    api
                      .revealLocalFile(downloaded.localPath)
                      .catch((e) => notify('error', String(e)))
                  }
                >
                  <FolderOpen size={14} aria-hidden="true" /> 打开所在目录
                </button>
              )}
            </div>
          </div>
        )}

        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          {!downloaded && update.downloadUrl && (
            <button
              type="button"
              className="btn-primary"
              disabled={downloading}
              onClick={handleDownload}
            >
              {downloading ? (
                <Loader2 size={15} className="spin" aria-hidden="true" />
              ) : (
                <Download size={15} aria-hidden="true" />
              )}
              {downloading
                ? '正在下载并校验…'
                : isAndroid
                  ? '应用内下载并安装更新'
                  : '应用内下载并校验新版'}
            </button>
          )}

          <div style={{ display: 'flex', gap: 8 }}>
            <button
              type="button"
              className="btn-subtle"
              style={{ flex: 1 }}
              onClick={() => {
                onIgnoreVersion(update.latestVersion);
                onClose();
              }}
            >
              忽略此版本
            </button>
            {update.releaseUrl && (
              <button
                type="button"
                className="btn-tinted"
                style={{ flex: 1 }}
                onClick={() =>
                  api.openExternalUrl(update.releaseUrl).catch((e) => notify('error', String(e)))
                }
              >
                <ExternalLink size={14} aria-hidden="true" /> Release 页面
              </button>
            )}
          </div>
        </div>
      </div>
    </dialog>
  );
}
