import { useCallback, useEffect, useState } from 'react';
import {
  Activity,
  Check,
  Crown,
  Database,
  Folder,
  LogOut,
  Monitor,
  Moon,
  Plus,
  RefreshCw,
  ShieldCheck,
  Sun,
  Trash2,
  UserCircle2,
} from 'lucide-react';
import { api, formatRelativeTime } from '../lib/tauri';
import type { AccountSummary, AppSettings, DiagnosticsReport, UserProfile } from '../types/api';

interface AccountViewProps {
  accounts: AccountSummary[];
  profile: UserProfile | null;
  settings: AppSettings;
  systemDark: boolean;
  onOpenLogin: () => void;
  onSwitchAccount: (key: string) => void;
  onRemoveAccount: (key: string) => void;
  onLogout: () => void;
  onRefreshProfile: () => void;
  onUpdateSettings: (next: AppSettings) => void;
  onCheckUpdates: () => void;
  checkingUpdate: boolean;
  notify: (kind: 'info' | 'success' | 'error', text: string) => void;
}

export function AccountView({
  accounts,
  profile,
  settings,
  systemDark,
  onOpenLogin,
  onSwitchAccount,
  onRemoveAccount,
  onLogout,
  onRefreshProfile,
  onUpdateSettings,
  onCheckUpdates,
  checkingUpdate,
  notify,
}: AccountViewProps) {
  const [downloadDirDraft, setDownloadDirDraft] = useState(settings.downloadDir);
  const [diag, setDiag] = useState<DiagnosticsReport | null>(null);
  const [diagLoading, setDiagLoading] = useState(false);
  const [renewing, setRenewing] = useState(false);

  useEffect(() => {
    setDownloadDirDraft(settings.downloadDir);
  }, [settings.downloadDir]);

  const runDiagnostics = useCallback(async () => {
    setDiagLoading(true);
    try {
      const report = await api.getDiagnostics();
      setDiag(report);
    } catch (e) {
      notify('error', String(e));
    } finally {
      setDiagLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    runDiagnostics();
  }, [runDiagnostics]);

  const activeAccount = accounts.find((a) => a.active) ?? null;

  async function handleSaveDir(e: React.FormEvent) {
    e.preventDefault();
    try {
      const saved = await api.saveSettings({
        ...settings,
        downloadDir: downloadDirDraft.trim(),
      });
      onUpdateSettings(saved);
      notify('success', '下载保存路径已更新');
      runDiagnostics();
    } catch (err) {
      notify('error', String(err));
    }
  }

  async function handleRenewNow() {
    setRenewing(true);
    try {
      const [acct] = await api.renewActiveSession();
      notify('success', `已静默换取新会话：剩余 ${acct.tokenRemaining}`);
      onRefreshProfile();
    } catch (err) {
      notify('error', String(err));
    } finally {
      setRenewing(false);
    }
  }

  async function handleClearCache() {
    try {
      await api.clearOfflineCache();
      notify('success', '离线缓存已清空');
      runDiagnostics();
    } catch (err) {
      notify('error', String(err));
    }
  }

  return (
    <div className="page-scroll">
      <div className="page-inner" style={{ maxWidth: 780 }}>
        <header className="page-header">
          <div>
            <h1 className="page-title">账户与设置</h1>
            <div className="page-subtitle">多账号持久化会话、外观主题、本地目录与网络诊断</div>
          </div>
          <div className="header-actions">
            <button type="button" className="btn-tinted" onClick={onOpenLogin}>
              <Plus size={15} aria-hidden="true" /> 添加账号
            </button>
          </div>
        </header>

        {/* Active Profile Hero Card */}
        <section className="settings-card" aria-label="当前账号概览">
          {activeAccount ? (
            <>
              <div className="settings-row">
                <div style={{ display: 'flex', alignItems: 'center', gap: 13, minWidth: 0 }}>
                  <div className="avatar-circle" style={{ width: 48, height: 48, fontSize: 18 }}>
                    {activeAccount.avatar ? (
                      <img src={activeAccount.avatar} alt={activeAccount.nickname} />
                    ) : (
                      activeAccount.nickname.slice(0, 1)
                    )}
                  </div>
                  <div className="settings-row-main">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <span style={{ fontSize: 16, fontWeight: 700 }}>{activeAccount.nickname}</span>
                      {activeAccount.isVip && (
                        <span className="pill-tag pill-vip">
                          <Crown size={11} aria-hidden="true" /> {activeAccount.vipName || 'VIP 会员'}
                        </span>
                      )}
                      <span
                        className={`pill-tag ${
                          activeAccount.tokenExpired ? 'pill-paid' : 'pill-free'
                        }`}
                      >
                        会话 {activeAccount.tokenRemaining}
                      </span>
                      {activeAccount.autoRenewEnabled && (
                        <span className="pill-tag pill-owned">自动续登已开启</span>
                      )}
                    </div>
                    <div className="settings-row-desc tabular-nums">
                      UID #{activeAccount.uid} · {activeAccount.phoneMasked} · 上次登录{' '}
                      {formatRelativeTime(activeAccount.lastLoginAt)}
                    </div>
                  </div>
                </div>
                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                  {activeAccount.autoRenewEnabled && (
                    <button
                      type="button"
                      className="btn-tinted"
                      style={{ padding: '6px 11px', fontSize: 12.5 }}
                      disabled={renewing}
                      onClick={handleRenewNow}
                    >
                      <RefreshCw size={13} className={renewing ? 'spin' : ''} aria-hidden="true" />
                      立即续期
                    </button>
                  )}
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label="刷新账号权益"
                    title="刷新账号权益"
                    onClick={onRefreshProfile}
                  >
                    <RefreshCw size={16} aria-hidden="true" />
                  </button>
                  <button type="button" className="btn-danger-soft" onClick={onLogout}>
                    <LogOut size={14} aria-hidden="true" /> 退出
                  </button>
                </div>
              </div>

              {profile && (
                <div className="settings-row" style={{ background: 'var(--bg-canvas)' }}>
                  <div className="meta-grid" style={{ width: '100%' }}>
                    <div>
                      <div className="meta-cell-label">免费配额状态</div>
                      <div className="meta-cell-value tabular-nums">
                        {profile.quota.freeDayLimit > 0
                          ? `今日 ${profile.quota.freeDayUsed}/${profile.quota.freeDayLimit} · 年度 ${profile.quota.freeYearUsed}/${profile.quota.freeYearLimit}`
                          : profile.quota.rawFreeHint || '以官方账号权益为准'}
                      </div>
                    </div>
                    <div>
                      <div className="meta-cell-label">付费 / 会员下载额度</div>
                      <div className="meta-cell-value tabular-nums">
                        {profile.quota.paidRemaining > 0
                          ? `剩余 ${profile.quota.paidRemaining} 次`
                          : profile.quota.rawPaidHint || `资料篮 ${profile.cartCount} 项`}
                      </div>
                    </div>
                  </div>
                </div>
              )}
            </>
          ) : (
            <div className="settings-row">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <div className="avatar-circle" style={{ width: 44, height: 44 }}>
                  <UserCircle2 size={22} aria-hidden="true" />
                </div>
                <div>
                  <div className="settings-row-title">当前为免登录浏览模式</div>
                  <div className="settings-row-desc">
                    可自由浏览与检索全站公开题库；登录本人账号后可持久化会话、同步云端收藏并下载授权资料。
                  </div>
                </div>
              </div>
              <button type="button" className="btn-primary" onClick={onOpenLogin}>
                登录账号
              </button>
            </div>
          )}
        </section>

        {/* Saved Accounts Switcher */}
        {accounts.length > 0 && (
          <>
            <div className="settings-group-title">已持久化的本地账号（共 {accounts.length} 个）</div>
            <section className="settings-card" aria-label="多账号切换">
              {accounts.map((acc) => (
                <div key={acc.key} className="settings-row">
                  <div className="settings-row-main">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 7, flexWrap: 'wrap' }}>
                      <span className="settings-row-title">{acc.nickname}</span>
                      {acc.active && <span className="pill-tag pill-owned">当前使用</span>}
                      {acc.autoRenewEnabled && <span className="pill-tag pill-free">自动续登</span>}
                      <span className="pill-tag pill-neutral">{acc.source}</span>
                    </div>
                    <div className="settings-row-desc tabular-nums">
                      {acc.phoneMasked} · 令牌 {acc.tokenRemaining}
                    </div>
                  </div>
                  <div style={{ display: 'flex', gap: 6 }}>
                    {!acc.active && (
                      <button
                        type="button"
                        className="btn-tinted"
                        style={{ padding: '5px 11px', fontSize: 12.5 }}
                        onClick={() => onSwitchAccount(acc.key)}
                      >
                        <Check size={14} aria-hidden="true" /> 切换
                      </button>
                    )}
                    <button
                      type="button"
                      className="icon-btn"
                      aria-label={`移除账号 ${acc.nickname}`}
                      style={{ color: 'var(--apple-red)' }}
                      onClick={() => onRemoveAccount(acc.key)}
                    >
                      <Trash2 size={15} aria-hidden="true" />
                    </button>
                  </div>
                </div>
              ))}
            </section>
          </>
        )}

        {/* Appearance & Preferences */}
        <div className="settings-group-title">外观与偏好</div>
        <section className="settings-card" aria-label="外观与下载目录设置">
          <div className="settings-row" style={{ flexWrap: 'wrap' }}>
            <div className="settings-row-main">
              <div className="settings-row-title">外观模式</div>
              <div className="settings-row-desc">
                默认跟随系统（当前系统：{systemDark ? '深色' : '浅色'}）
              </div>
            </div>
            <div className="segmented" role="radiogroup" aria-label="外观模式选择">
              {(
                [
                  { id: 'system', label: '跟随系统', icon: Monitor },
                  { id: 'light', label: '浅色', icon: Sun },
                  { id: 'dark', label: '深色', icon: Moon },
                ] as const
              ).map(({ id, label, icon: Icon }) => (
                <button
                  key={id}
                  type="button"
                  role="radio"
                  aria-checked={settings.theme === id}
                  className={settings.theme === id ? 'active' : ''}
                  onClick={() => onUpdateSettings({ ...settings, theme: id })}
                >
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                    <Icon size={13} aria-hidden="true" /> {label}
                  </span>
                </button>
              ))}
            </div>
          </div>

          <form className="settings-row" style={{ flexDirection: 'column', alignItems: 'stretch' }} onSubmit={handleSaveDir}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
              <Folder size={15} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
              <label htmlFor="dl-dir-input" className="settings-row-title">
                本地下载保存目录
              </label>
            </div>
            <div style={{ display: 'flex', gap: 8 }}>
              <input
                id="dl-dir-input"
                className="text-input"
                value={downloadDirDraft}
                onChange={(e) => setDownloadDirDraft(e.target.value)}
              />
              <button type="submit" className="btn-tinted" style={{ flex: '0 0 auto' }}>
                保存路径
              </button>
            </div>
          </form>

          <div className="settings-row">
            <div className="settings-row-main">
              <div className="settings-row-title">启动时自动检查更新</div>
              <div className="settings-row-desc">
                {diag
                  ? `当前 v${diag.appVersion} · ${diag.updateChannel}`
                  : '自动比对最新版本，支持应用内 SHA-256 校验下载'}
              </div>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <input
                type="checkbox"
                aria-label="启动时自动检查更新"
                checked={settings.autoCheckUpdates}
                onChange={(e) =>
                  onUpdateSettings({ ...settings, autoCheckUpdates: e.target.checked })
                }
                style={{ accentColor: 'var(--apple-blue)', width: 18, height: 18, cursor: 'pointer' }}
              />
              <button
                type="button"
                className="btn-tinted"
                style={{ padding: '6px 11px', fontSize: 12.5 }}
                disabled={checkingUpdate}
                onClick={onCheckUpdates}
              >
                <RefreshCw size={13} className={checkingUpdate ? 'spin' : ''} aria-hidden="true" />
                检查更新
              </button>
            </div>
          </div>
        </section>

        {/* Cache & Diagnostics (MyXLF inspired) */}
        <div className="settings-group-title">离线缓存与诊断</div>
        <section className="settings-card" aria-label="诊断信息">
          <div className="settings-row">
            <div className="settings-row-main">
              <div className="settings-row-title" style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
                <Activity size={15} style={{ color: 'var(--apple-green)' }} aria-hidden="true" />
                <span>菁师帮服务连通性</span>
              </div>
              <div className="settings-row-desc tabular-nums">
                {diag
                  ? `${diag.platform} · ${diag.apiReachable ? '服务正常' : '连接受限'} · 延迟 ${diag.apiLatencyMs} ms`
                  : '正在检测…'}
              </div>
            </div>
            <button
              type="button"
              className="btn-subtle"
              disabled={diagLoading}
              onClick={runDiagnostics}
            >
              <RefreshCw size={13} className={diagLoading ? 'spin' : ''} aria-hidden="true" /> 检测
            </button>
          </div>

          <div className="settings-row">
            <div className="settings-row-main">
              <div className="settings-row-title" style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
                <Database size={15} style={{ color: 'var(--apple-indigo)' }} aria-hidden="true" />
                <span>离线缓存快照</span>
              </div>
              <div className="settings-row-desc tabular-nums">
                {diag
                  ? `列表缓存 ${diag.cachedQueries} 组 · 详情缓存 ${diag.cachedDetails} 份 · 本地附件 ${diag.localDownloads} 份`
                  : '统计中…'}
              </div>
            </div>
            <button type="button" className="btn-subtle" onClick={handleClearCache}>
              清空缓存
            </button>
          </div>

          <div className="settings-row">
            <div className="settings-row-main">
              <div className="settings-row-title" style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
                <ShieldCheck size={15} style={{ color: 'var(--apple-blue)' }} aria-hidden="true" />
                <span>合规与权限说明</span>
              </div>
              <div className="settings-row-desc">
                JingshiDesk 使用 Rust + Tauri v2 构建，仅调用菁师帮官方公开目录接口与授权下载接口，严格遵守平台付费与配额校验。
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
