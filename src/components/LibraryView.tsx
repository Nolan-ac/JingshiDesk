import { useCallback, useEffect, useState } from 'react';
import {
  Clock,
  FileCheck2,
  FolderOpen,
  HardDrive,
  Heart,
  Loader2,
  RefreshCw,
  Search,
  ShoppingBag,
  Trash2,
} from 'lucide-react';
import { api, formatBytes, formatRelativeTime, getSubjectBadge } from '../lib/tauri';
import type { CloudLibraryPage, LocalDownloadEntry } from '../types/api';

type LibraryTab = 'local' | 'favorites' | 'purchased' | 'downloads' | 'cart' | 'history';

const TABS: { id: LibraryTab; label: string }[] = [
  { id: 'local', label: '本地已下载' },
  { id: 'favorites', label: '云端收藏' },
  { id: 'purchased', label: '已购资源' },
  { id: 'downloads', label: '云端记录' },
  { id: 'cart', label: '资料篮' },
  { id: 'history', label: '足迹' },
];

interface LibraryViewProps {
  accountKey: string | null;
  localDownloads: LocalDownloadEntry[];
  selectedId: number | null;
  onRefreshLocal: () => void;
  onSelectPaper: (id: number) => void;
  onRequestLogin: () => void;
  notify: (kind: 'info' | 'success' | 'error', text: string) => void;
}

export function LibraryView({
  accountKey,
  localDownloads,
  selectedId,
  onRefreshLocal,
  onSelectPaper,
  onRequestLogin,
  notify,
}: LibraryViewProps) {
  const isLoggedIn = Boolean(accountKey);
  const [tab, setTab] = useState<LibraryTab>('local');
  const [localFilter, setLocalFilter] = useState('');
  const [cloudData, setCloudData] = useState<CloudLibraryPage | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  const loadCloudTab = useCallback(
    async (target: LibraryTab) => {
      if (target === 'local' || !isLoggedIn) return;
      setLoading(true);
      setError('');
      try {
        const res = await api.fetchCloudLibrary(target, 1, 30);
        setCloudData(res);
      } catch (e) {
        setError(String(e));
        setCloudData(null);
      } finally {
        setLoading(false);
      }
    },
    [isLoggedIn],
  );

  useEffect(() => {
    if (tab === 'local') {
      onRefreshLocal();
    } else {
      loadCloudTab(tab);
    }
  }, [tab, accountKey, onRefreshLocal, loadCloudTab]);

  const filteredLocal = localDownloads.filter((item) => {
    if (!localFilter.trim()) return true;
    const q = localFilter.trim().toLowerCase();
    return (
      item.storeName.toLowerCase().includes(q) ||
      item.storeSubject.toLowerCase().includes(q) ||
      item.fileName.toLowerCase().includes(q) ||
      item.district.toLowerCase().includes(q)
    );
  });

  async function handleDeleteLocal(entry: LocalDownloadEntry) {
    try {
      await api.deleteLocalDownload(entry.id, true);
      notify('success', `已删除本地文件：${entry.fileName}`);
      onRefreshLocal();
    } catch (e) {
      notify('error', String(e));
    }
  }

  return (
    <div className="page-scroll">
      <div className="page-inner">
        <header className="page-header">
          <div>
            <h1 className="page-title">资料库</h1>
            <div className="page-subtitle">本地离线文件管理与菁师帮云端同步记录</div>
          </div>
          <button
            type="button"
            className="icon-btn"
            aria-label="刷新资料库"
            onClick={() => (tab === 'local' ? onRefreshLocal() : loadCloudTab(tab))}
          >
            <RefreshCw size={17} className={loading ? 'spin' : ''} aria-hidden="true" />
          </button>
        </header>

        <div className="chip-wrap" role="tablist" aria-label="资料库分类">
          {TABS.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={tab === t.id}
              className={`chip ${tab === t.id ? 'selected' : ''}`}
              onClick={() => setTab(t.id)}
            >
              {t.label}
              {t.id === 'local' && localDownloads.length > 0 && (
                <span className="tabular-nums" style={{ opacity: 0.85 }}>
                  ({localDownloads.length})
                </span>
              )}
            </button>
          ))}
        </div>

        {tab === 'local' ? (
          <>
            <div className="search-input-shell">
              <Search size={16} className="search-icon" aria-hidden="true" />
              <label htmlFor="local-lib-search" className="visually-hidden">
                搜索本地已下载试卷
              </label>
              <input
                id="local-lib-search"
                type="search"
                placeholder="筛选本地已下载试卷、文件名或学科…"
                value={localFilter}
                onChange={(e) => setLocalFilter(e.target.value)}
              />
            </div>

            <div className="paper-list-card">
              {filteredLocal.length === 0 ? (
                <div className="empty-state">
                  <div className="empty-icon">
                    <HardDrive size={24} aria-hidden="true" />
                  </div>
                  <div style={{ fontWeight: 600, color: 'var(--label-primary)' }}>
                    {localDownloads.length === 0 ? '暂无本地下载文件' : '没有匹配的本地文件'}
                  </div>
                  <div style={{ fontSize: 12.5 }}>
                    在题库中下载免费或已购试卷后，将自动归档于此，支持离线查阅。
                  </div>
                </div>
              ) : (
                filteredLocal.map((entry) => {
                  const b = getSubjectBadge(entry.storeSubject);
                  return (
                    <div
                      key={entry.id}
                      className="settings-row"
                      style={{ alignItems: 'center', gap: 12 }}
                    >
                      <span className="subject-glyph" style={{ background: b.color }} aria-hidden="true">
                        {b.short}
                      </span>
                      <div className="settings-row-main">
                        <div className="settings-row-title">{entry.storeName}</div>
                        <div className="settings-row-desc tabular-nums">
                          {entry.formatLabel} · {formatBytes(entry.sizeBytes)} ·{' '}
                          {formatRelativeTime(entry.downloadedAt)}
                          {!entry.exists ? ' · 文件已移出原路径' : ''}
                        </div>
                      </div>
                      <div style={{ display: 'flex', gap: 6, flex: '0 0 auto' }}>
                        <button
                          type="button"
                          className="btn-tinted"
                          style={{ padding: '5px 10px', fontSize: 12 }}
                          disabled={!entry.exists}
                          onClick={() =>
                            api.openLocalFile(entry.localPath).catch((e) => notify('error', String(e)))
                          }
                        >
                          <FileCheck2 size={14} aria-hidden="true" /> 打开
                        </button>
                        <button
                          type="button"
                          className="icon-btn"
                          aria-label="在文件夹中显示"
                          title="在文件夹中显示"
                          disabled={!entry.exists}
                          onClick={() =>
                            api.revealLocalFile(entry.localPath).catch((e) => notify('error', String(e)))
                          }
                        >
                          <FolderOpen size={15} aria-hidden="true" />
                        </button>
                        <button
                          type="button"
                          className="icon-btn"
                          aria-label="删除本地记录及文件"
                          title="删除本地记录及文件"
                          style={{ color: 'var(--apple-red)' }}
                          onClick={() => handleDeleteLocal(entry)}
                        >
                          <Trash2 size={15} aria-hidden="true" />
                        </button>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </>
        ) : !isLoggedIn ? (
          <div className="paper-list-card">
            <div className="empty-state">
              <div className="empty-icon">
                {tab === 'favorites' ? (
                  <Heart size={22} aria-hidden="true" />
                ) : tab === 'cart' ? (
                  <ShoppingBag size={22} aria-hidden="true" />
                ) : (
                  <Clock size={22} aria-hidden="true" />
                )}
              </div>
              <div style={{ fontWeight: 600, color: 'var(--label-primary)' }}>登录后同步云端资料库</div>
              <div style={{ fontSize: 12.5 }}>
                使用微信扫码或短信验证码登录菁师帮，即可在此同步收藏、已购试卷、资料篮与下载足迹。
              </div>
              <button type="button" className="btn-primary" onClick={onRequestLogin}>
                立即登录
              </button>
            </div>
          </div>
        ) : loading ? (
          <div className="paper-list-card">
            <div className="empty-state">
              <Loader2 size={24} className="spin" style={{ color: 'var(--apple-blue)' }} />
              <div>正在同步云端记录…</div>
            </div>
          </div>
        ) : error ? (
          <div className="paper-list-card">
            <div className="empty-state">
              <div style={{ color: 'var(--apple-red)', fontWeight: 600 }}>同步失败</div>
              <div style={{ fontSize: 12.5 }}>{error}</div>
              <button type="button" className="btn-tinted" onClick={() => loadCloudTab(tab)}>
                重试
              </button>
            </div>
          </div>
        ) : !cloudData || cloudData.items.length === 0 ? (
          <div className="paper-list-card">
            <div className="empty-state">
              <div style={{ fontWeight: 600, color: 'var(--label-primary)' }}>这里还没有记录</div>
              <div style={{ fontSize: 12.5 }}>你在题库中收藏、加篮或购买的试卷会自动出现在此处。</div>
            </div>
          </div>
        ) : (
          <div className="paper-list-card" role="list">
            {cloudData.items.map((item) => {
              const badge = getSubjectBadge(item.store_subject);
              return (
                <button
                  key={`${tab}-${item.id}`}
                  type="button"
                  role="listitem"
                  className={`paper-row ${selectedId === item.id ? 'selected' : ''}`}
                  onClick={() => onSelectPaper(item.id)}
                >
                  <span className="subject-glyph" style={{ background: badge.color }} aria-hidden="true">
                    {badge.short}
                  </span>
                  <div className="paper-body">
                    <div className="paper-title">{item.store_name}</div>
                    <div className="paper-meta-row">
                      {item.district && <span className="pill-tag pill-neutral">{item.district}</span>}
                      {item.store_type && <span className="pill-tag pill-neutral">{item.store_type}</span>}
                      {item.add_time && <span>{item.add_time}</span>}
                    </div>
                  </div>
                  <div className="paper-trailing">
                    {item.is_pay || tab === 'purchased' ? (
                      <span className="pill-tag pill-owned">已购</span>
                    ) : item.price <= 0 ? (
                      <span className="pill-tag pill-free">免费</span>
                    ) : (
                      <span className="pill-tag pill-paid tabular-nums">¥{item.price.toFixed(0)}</span>
                    )}
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
