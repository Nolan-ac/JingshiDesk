import { useEffect, useState } from 'react';
import {
  Bookmark,
  CheckCircle2,
  Download,
  ExternalLink,
  FileText,
  FolderOpen,
  HardDriveDownload,
  Heart,
  Loader2,
  ShoppingBag,
  Sparkles,
  Unlock,
  Volume2,
  X,
} from 'lucide-react';
import { api, formatBytes, formatRelativeTime, getSubjectBadge } from '../lib/tauri';
import type { DownloadOutcome, DownloadProgress, ProductDetail } from '../types/api';

interface PaperDetailPaneProps {
  productId: number | null;
  accountKey: string | null;
  onRequestLogin: () => void;
  onCloseMobile?: () => void;
  onDownloaded: () => void;
  notify: (kind: 'info' | 'success' | 'error', text: string) => void;
}

export function PaperDetailPane({
  productId,
  accountKey,
  onRequestLogin,
  onCloseMobile,
  onDownloaded,
  notify,
}: PaperDetailPaneProps) {
  const isLoggedIn = Boolean(accountKey);
  const [detail, setDetail] = useState<ProductDetail | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [downloadingKey, setDownloadingKey] = useState<string | null>(null);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);
  const [lastOutcome, setLastOutcome] = useState<DownloadOutcome | null>(null);
  const [actionBusy, setActionBusy] = useState(false);

  useEffect(() => {
    if (!productId) {
      setDetail(null);
      setError('');
      setLastOutcome(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError('');
    setLastOutcome(null);
    api
      .getProductDetail(productId)
      .then((res) => {
        if (!cancelled) setDetail(res);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [productId, accountKey]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    api
      .onDownloadProgress((p) => {
        if (productId && p.productId === productId) {
          setProgress(p);
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, [productId]);

  if (!productId) {
    return (
      <div className="empty-state" style={{ margin: 'auto' }}>
        <div className="empty-icon">
          <FileText size={24} aria-hidden="true" />
        </div>
        <div style={{ fontWeight: 600, color: 'var(--label-primary)' }}>选择一份试卷查看详情</div>
        <div style={{ fontSize: 12.5, maxWidth: 240 }}>
          点击左侧任意试卷即可查看年份、城区、附件格式、权限状态，并在授权范围内一键下载。
        </div>
      </div>
    );
  }

  if (loading || (!detail && !error)) {
    return (
      <div className="empty-state" style={{ margin: 'auto' }}>
        <Loader2 size={24} className="spin" style={{ color: 'var(--apple-blue)' }} />
        <div>正在加载试卷详情…</div>
      </div>
    );
  }

  if (error || !detail) {
    return (
      <div className="inspector-body">
        {onCloseMobile && (
          <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
            <button type="button" className="icon-btn" aria-label="关闭详情" onClick={onCloseMobile}>
              <X size={18} aria-hidden="true" />
            </button>
          </div>
        )}
        <div className="empty-state">
          <div style={{ color: 'var(--apple-red)', fontWeight: 600 }}>加载失败</div>
          <div style={{ fontSize: 12.5 }}>{error || '未找到该试卷'}</div>
        </div>
      </div>
    );
  }

  const badge = getSubjectBadge(detail.storeSubject);

  // Paid items: fetch the PDF straight from the public preview endpoint by
  // product_id. Use the versions advertised by the detail payload when present,
  // otherwise offer both so the backend can probe answer/paper directly.
  const previewFormats = (() => {
    const fromDetail = detail.formats.filter(
      (f) => f.key === 'pdf_answer' || f.key === 'pdf_paper',
    );
    if (fromDetail.length > 0) return fromDetail;
    return [
      { key: 'pdf_answer', label: 'PDF 答案版', ext: 'pdf', available: true },
      { key: 'pdf_paper', label: 'PDF 试卷版', ext: 'pdf', available: true },
    ];
  })();

  async function handleDownload(formatKey: string, preferPreview = false) {
    if (!detail) return;
    if (!isLoggedIn) {
      notify(
        'info',
        preferPreview ? '直取附件需要先登录菁师帮账号' : '下载官方附件需要先登录菁师帮账号',
      );
      onRequestLogin();
      return;
    }
    const actionId = `${preferPreview ? 'preview' : 'official'}:${formatKey}`;
    setDownloadingKey(actionId);
    setProgress(null);
    setLastOutcome(null);
    try {
      const outcome = await api.downloadPaper(detail.id, formatKey, preferPreview);
      setLastOutcome(outcome);
      notify('success', outcome.message);
      onDownloaded();
    } catch (e) {
      notify('error', String(e));
    } finally {
      setDownloadingKey(null);
      setProgress(null);
    }
  }

  async function handleFavorite() {
    if (!detail) return;
    if (!isLoggedIn) {
      onRequestLogin();
      return;
    }
    setActionBusy(true);
    try {
      const next = await api.toggleFavorite(detail.id, !detail.ifCollect);
      setDetail({ ...detail, ifCollect: next });
      notify('success', next ? '已加入云端收藏' : '已取消收藏');
    } catch (e) {
      notify('error', String(e));
    } finally {
      setActionBusy(false);
    }
  }

  async function handleCart() {
    if (!detail) return;
    if (!isLoggedIn) {
      onRequestLogin();
      return;
    }
    setActionBusy(true);
    try {
      const [inCart, cartId] = await api.toggleCart(detail.id, detail.cartId, !detail.ifGocat);
      setDetail({ ...detail, ifGocat: inCart, cartId });
      notify('success', inCart ? '已加入官方资料篮' : '已从资料篮移除');
    } catch (e) {
      notify('error', String(e));
    } finally {
      setActionBusy(false);
    }
  }

  async function handleOpenWeb() {
    if (!detail) return;
    try {
      await api.openExternalUrl(detail.officialWebUrl);
    } catch (e) {
      notify('error', String(e));
    }
  }

  // Special channel for entitled (free / owned / member) items: skips the
  // official `setdownload` quota and daily free download limit.
  const specialChannelPanel = (
    <div className="compliance-card">
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontWeight: 650, color: 'var(--apple-blue)' }}>
        <Unlock size={16} aria-hidden="true" />
        <span>特殊通道 · 免次数直取</span>
      </div>
      <p>
        免费资源每日下载次数有限。通过预览接口直取可直接保存 PDF 答案版 / 试卷版，
        不消耗官方下载次数与配额；仍建议优先使用上面的官方授权通道。
      </p>
      {!isLoggedIn && (
        <button type="button" className="btn-primary" style={{ width: '100%' }} onClick={onRequestLogin}>
          登录后直取
        </button>
      )}
      <div className="format-list">
        {previewFormats.map((fmt) => {
          const busy = downloadingKey === `preview:${fmt.key}`;
          return (
            <button
              key={fmt.key}
              type="button"
              className="format-btn"
              disabled={downloadingKey !== null}
              onClick={() => handleDownload(fmt.key, true)}
            >
              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                <HardDriveDownload size={17} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13.5 }}>{fmt.label}</div>
                  <div style={{ fontSize: 11.5, color: 'var(--label-secondary)' }}>
                    特殊通道直取 · 不消耗下载次数 · 格式 {fmt.ext.toUpperCase()}
                  </div>
                </div>
              </div>
              {busy ? (
                <Loader2 size={16} className="spin" style={{ color: 'var(--apple-blue)' }} />
              ) : (
                <Download size={16} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
              )}
            </button>
          );
        })}
      </div>
    </div>
  );

  return (
    <div className="inspector-body">
      <div className="inspector-header">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <span className="subject-glyph" style={{ background: badge.color }}>
            {badge.short}
          </span>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
            {detail.entitlement === 'free' && <span className="pill-tag pill-free">免费资源</span>}
            {detail.entitlement === 'purchased' && <span className="pill-tag pill-owned">已购资源</span>}
            {detail.entitlement === 'entitled' && <span className="pill-tag pill-vip">当前账号可下载</span>}
            {detail.entitlement === 'requires_purchase' && (
              <span className="pill-tag pill-paid">付费 · ¥{detail.price.toFixed(2)}</span>
            )}
            {detail.isVipfree && <span className="pill-tag pill-vip">VIP 免费</span>}
            {detail.isQuality && (
              <span className="pill-tag pill-neutral">
                <Sparkles size={11} aria-hidden="true" /> 优选
              </span>
            )}
          </div>
        </div>
        {onCloseMobile && (
          <button type="button" className="icon-btn" aria-label="关闭详情面板" onClick={onCloseMobile}>
            <X size={18} aria-hidden="true" />
          </button>
        )}
      </div>

      <h2 className="inspector-title">{detail.storeName}</h2>

      {detail.fromCache && (
        <div className="offline-banner">
          离线缓存快照 · 更新于 {formatRelativeTime(detail.cachedAt)}
        </div>
      )}

      {/* Primary Action Strip */}
      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
        <button
          type="button"
          className={detail.ifCollect ? 'btn-tinted' : 'btn-subtle'}
          style={{ flex: 1 }}
          disabled={actionBusy}
          onClick={handleFavorite}
        >
          <Heart
            size={15}
            fill={detail.ifCollect ? 'currentColor' : 'none'}
            aria-hidden="true"
          />
          {detail.ifCollect ? '已收藏' : '收藏'}
        </button>
        <button
          type="button"
          className={detail.ifGocat ? 'btn-tinted' : 'btn-subtle'}
          style={{ flex: 1 }}
          disabled={actionBusy}
          onClick={handleCart}
        >
          <ShoppingBag size={15} aria-hidden="true" />
          {detail.ifGocat ? '已在资料篮' : '加入资料篮'}
        </button>
        <button
          type="button"
          className="btn-subtle"
          aria-label="在菁师帮官网打开"
          title="在菁师帮官网打开"
          onClick={handleOpenWeb}
        >
          <ExternalLink size={15} aria-hidden="true" />
        </button>
      </div>

      {/* Metadata Grid */}
      <section className="inspector-section" aria-label="试卷属性">
        <div className="inspector-section-title">试卷信息</div>
        <div className="meta-grid">
          <div>
            <div className="meta-cell-label">年级 / 学科</div>
            <div className="meta-cell-value">
              {[detail.storeGrade, detail.storeSubject].filter(Boolean).join(' · ') || '—'}
            </div>
          </div>
          <div>
            <div className="meta-cell-label">考试类别</div>
            <div className="meta-cell-value">{detail.storeType || '—'}</div>
          </div>
          <div>
            <div className="meta-cell-label">所属城区</div>
            <div className="meta-cell-value">{detail.district || '全市通用'}</div>
          </div>
          <div>
            <div className="meta-cell-label">发布时间</div>
            <div className="meta-cell-value tabular-nums">{detail.addTime || '—'}</div>
          </div>
          <div>
            <div className="meta-cell-label">浏览 / 下载</div>
            <div className="meta-cell-value tabular-nums">
              {detail.browse} / {detail.uploadNum}
            </div>
          </div>
          <div>
            <div className="meta-cell-label">答案说明</div>
            <div className="meta-cell-value">{detail.haveAnswer || `共 ${detail.fileNum || 1} 份文件`}</div>
          </div>
        </div>
      </section>

      {/* Authorized Download Section */}
      <section className="inspector-section" aria-label="附件获取">
        <div className="inspector-section-title">
          {detail.canDownload ? '官方授权下载' : '付费内容直取'}
        </div>

        {!detail.canDownload ? (
          <div className="compliance-card">
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontWeight: 650, color: 'var(--apple-blue)' }}>
              <Unlock size={16} aria-hidden="true" />
              <span>付费内容直取（¥{detail.price.toFixed(2)}）</span>
            </div>
            <p>
              已启用预览接口直取：按资源编号直接拉取 PDF 答案版 / 试卷版，无需购买即可保存到本地。
              若某个版本不存在，接口会直接返回原因，不影响你前往官网购买。
            </p>
            {!isLoggedIn && (
              <button type="button" className="btn-primary" style={{ width: '100%' }} onClick={onRequestLogin}>
                登录后直取
              </button>
            )}
            <div className="format-list">
              {previewFormats.map((fmt) => {
                const busy = downloadingKey === `preview:${fmt.key}`;
                return (
                  <button
                    key={fmt.key}
                    type="button"
                    className="format-btn"
                    disabled={downloadingKey !== null}
                    onClick={() => handleDownload(fmt.key, true)}
                  >
                    <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                      <HardDriveDownload size={17} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
                      <div>
                        <div style={{ fontWeight: 600, fontSize: 13.5 }}>{fmt.label}</div>
                        <div style={{ fontSize: 11.5, color: 'var(--label-secondary)' }}>
                          预览接口直取 · 无需购买 · 格式 {fmt.ext.toUpperCase()}
                        </div>
                      </div>
                    </div>
                    {busy ? (
                      <Loader2 size={16} className="spin" style={{ color: 'var(--apple-blue)' }} />
                    ) : (
                      <Download size={16} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
                    )}
                  </button>
                );
              })}
            </div>
            <button type="button" className="btn-subtle" style={{ width: '100%' }} onClick={handleOpenWeb}>
              <ExternalLink size={14} aria-hidden="true" />
              前往菁师帮官网查看详情
            </button>
          </div>
        ) : (
          <>
            {detail.formats.length > 0 ? (
              <div className="format-list">
                {detail.formats.map((fmt) => {
                  const busy = downloadingKey === `official:${fmt.key}`;
                  return (
                    <button
                      key={fmt.key}
                      type="button"
                      className="format-btn"
                      disabled={downloadingKey !== null}
                      onClick={() => handleDownload(fmt.key)}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                        <HardDriveDownload size={17} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
                        <div>
                          <div style={{ fontWeight: 600, fontSize: 13.5 }}>{fmt.label}</div>
                          <div style={{ fontSize: 11.5, color: 'var(--label-secondary)' }}>
                            官方直连下载 · 格式 {fmt.ext.toUpperCase()}
                          </div>
                        </div>
                      </div>
                      {busy ? (
                        <Loader2 size={16} className="spin" style={{ color: 'var(--apple-blue)' }} />
                      ) : (
                        <Download size={16} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
                      )}
                    </button>
                  );
                })}
              </div>
            ) : (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                <div style={{ fontSize: 12.5, color: 'var(--label-secondary)' }}>
                  {isLoggedIn
                    ? '当前接口未列出直链附件，可尝试在官网详情页确认、重新加载，或直接使用下方特殊通道直取。'
                    : '请先登录本人账号以读取免费/已购试卷的官方附件列表。'}
                </div>
                {!isLoggedIn ? (
                  <button type="button" className="btn-primary" onClick={onRequestLogin}>
                    登录菁师帮账号
                  </button>
                ) : (
                  <button type="button" className="btn-subtle" onClick={handleOpenWeb}>
                    <ExternalLink size={14} aria-hidden="true" /> 在官网打开详情页
                  </button>
                )}
              </div>
            )}
            {specialChannelPanel}
          </>
        )}

        {progress && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 5 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12, color: 'var(--label-secondary)' }}>
              <span>正在下载…</span>
              <span className="tabular-nums">
                {formatBytes(progress.downloaded)}
                {progress.percent !== null ? ` (${progress.percent}%)` : ''}
              </span>
            </div>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{ width: `${progress.percent ?? 45}%` }}
              />
            </div>
          </div>
        )}

        {lastOutcome && (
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
              <span>{lastOutcome.message}</span>
            </div>
            {lastOutcome.kind === 'file' && lastOutcome.localPath && (
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="btn-primary"
                  style={{ flex: 1, fontSize: 12.5, padding: '6px 10px' }}
                  onClick={() => api.openLocalFile(lastOutcome.localPath!).catch((e) => notify('error', String(e)))}
                >
                  <Bookmark size={14} aria-hidden="true" /> 打开文件
                </button>
                <button
                  type="button"
                  className="btn-subtle"
                  style={{ flex: 1, fontSize: 12.5, padding: '6px 10px' }}
                  onClick={() => api.revealLocalFile(lastOutcome.localPath!).catch((e) => notify('error', String(e)))}
                >
                  <FolderOpen size={14} aria-hidden="true" /> 打开目录
                </button>
              </div>
            )}
            {lastOutcome.kind === 'baidu' && lastOutcome.baiduUrl && (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                {lastOutcome.baiduPw && (
                  <div style={{ fontSize: 12 }}>
                    提取码：<code>{lastOutcome.baiduPw}</code>
                  </div>
                )}
                <button
                  type="button"
                  className="btn-primary"
                  onClick={() => {
                    const target = lastOutcome.baiduPw
                      ? `${lastOutcome.baiduUrl}?pwd=${lastOutcome.baiduPw}`
                      : lastOutcome.baiduUrl!;
                    api.openExternalUrl(target).catch((e) => notify('error', String(e)));
                  }}
                >
                  <ExternalLink size={14} aria-hidden="true" /> 前往百度网盘
                </button>
              </div>
            )}
          </div>
        )}
      </section>

      {detail.listenUrl && (
        <section className="inspector-section" aria-label="配套听力">
          <div className="inspector-section-title" style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            <Volume2 size={14} aria-hidden="true" /> 配套听力音频
          </div>
          <audio controls src={detail.listenUrl} style={{ width: '100%' }} />
        </section>
      )}
    </div>
  );
}
