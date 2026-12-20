import { useCallback, useEffect, useRef, useState } from 'react';
import { BookOpen, FolderHeart, Sparkles, UserCircle2 } from 'lucide-react';
import { api } from './lib/tauri';
import type {
  AccountSummary,
  AppSettings,
  FilterOptions,
  LocalDownloadEntry,
  ProductListResponse,
  ProductQuery,
  UpdateCheckResult,
  UserProfile,
} from './types/api';
import { BrowseView } from './components/BrowseView';
import { LibraryView } from './components/LibraryView';
import { AccountView } from './components/AccountView';
import { PaperDetailPane } from './components/PaperDetailPane';
import { LoginDialog } from './components/LoginDialog';
import { UpdateDialog } from './components/UpdateDialog';
import { ToastHost, type ToastItem } from './components/ToastHost';

type NavDestination = 'browse' | 'curated' | 'library' | 'account';

const DEFAULT_FILTERS: FilterOptions = {
  city_name: '北京',
  platform_name: '北京题库',
  grades: ['高三', '高二', '高一', '初三', '初二', '初一', '六年级', '五年级', '四年级', '三年级', '二年级', '一年级'],
  subjects: ['语文', '数学', '英语', '物理', '化学', '生物', '政治', '历史', '地理', '道法', '综合'],
  exam_types: ['真题', '(上)期中', '(上)期末', '(下)期中', '(下)期末', '一模', '二模', '三模', '月考', '合格考试', '分班考试'],
  years: ['2027', '2026', '2025', '2024', '2023', '2022', '2021', '2020'],
  districts: ['海淀', '西城', '东城', '朝阳', '丰台', '石景山', '通州', '大兴', '昌平', '顺义'],
};

const INITIAL_QUERY: ProductQuery = {
  page: 1,
  limit: 20,
  keyword: '',
  storeSubject: '',
  storeGrade: '',
  storeType: '',
  storeYear: '',
  district: '',
  selectOrder: '',
  includeAssembly: true,
  onlyDownloadable: false,
  sourceMode: 'paper',
};

const DEFAULT_SETTINGS: AppSettings = {
  downloadDir: '',
  defaultGrade: '',
  defaultSubject: '',
  theme: 'system',
  autoCheckUpdates: true,
  ignoredVersion: '',
};

function applyColorScheme(theme: AppSettings['theme']) {
  const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  const content = theme === 'system' ? 'light dark' : theme;
  if (meta) meta.content = content;
  try {
    if (theme === 'system') {
      localStorage.removeItem('color-scheme');
    } else {
      localStorage.setItem('color-scheme', theme);
    }
  } catch {
    // Ignore storage quota / sandbox restrictions
  }
}

export function App() {
  const [nav, setNav] = useState<NavDestination>('browse');
  const [filters, setFilters] = useState<FilterOptions>(DEFAULT_FILTERS);
  const [query, setQuery] = useState<ProductQuery>(INITIAL_QUERY);
  const [catalog, setCatalog] = useState<ProductListResponse | null>(null);
  const [catalogLoading, setCatalogLoading] = useState(false);
  const [catalogError, setCatalogError] = useState('');

  const [selectedPaperId, setSelectedPaperId] = useState<number | null>(null);
  const [mobileDetailOpen, setMobileDetailOpen] = useState(false);

  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [profile, setProfile] = useState<UserProfile | null>(null);
  const [localDownloads, setLocalDownloads] = useState<LocalDownloadEntry[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [loginOpen, setLoginOpen] = useState(false);
  const [availableUpdate, setAvailableUpdate] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  const [systemDark, setSystemDark] = useState(
    () => window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? false,
  );
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastSeq = useRef(0);

  const notify = useCallback((kind: 'info' | 'success' | 'error', text: string) => {
    const id = ++toastSeq.current;
    setToasts((prev) => [...prev.slice(-2), { id, kind, text }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3200);
  }, []);

  // Track OS color scheme for settings display
  useEffect(() => {
    const mq = window.matchMedia?.('(prefers-color-scheme: dark)');
    if (!mq) return;
    const handler = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener('change', handler);
    return () => mq.removeEventListener('change', handler);
  }, []);

  const refreshAccountsAndProfile = useCallback(async () => {
    try {
      const list = await api.listAccounts();
      setAccounts(list);
      if (list.some((a) => a.active)) {
        const prof = await api.getCurrentProfile().catch(() => null);
        setProfile(prof);
        const updatedList = await api.listAccounts();
        setAccounts(updatedList);
      } else {
        setProfile(null);
      }
    } catch {
      // Ignore if running outside Tauri runtime during static preview
    }
  }, []);

  const refreshLocalDownloads = useCallback(async () => {
    try {
      const list = await api.listLocalDownloads();
      setLocalDownloads(list);
    } catch {
      // Ignore outside Tauri
    }
  }, []);

  const handleCheckUpdates = useCallback(
    async (silent = false, ignoredVersionOverride?: string) => {
      setCheckingUpdate(true);
      try {
        const res = await api.checkForUpdates();
        if (res.hasUpdate) {
          const skipVer = ignoredVersionOverride ?? settings.ignoredVersion;
          if (silent && skipVer && skipVer === res.latestVersion) {
            return;
          }
          setAvailableUpdate(res);
        } else if (!silent) {
          notify('success', `当前已是最新版本 v${res.currentVersion}`);
        }
      } catch (e) {
        if (!silent) {
          notify('error', `检查更新失败：${String(e)}`);
        }
      } finally {
        setCheckingUpdate(false);
      }
    },
    [notify, settings.ignoredVersion],
  );

  // Initial hydration
  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        setSettings(s);
        applyColorScheme(s.theme);
        if (s.autoCheckUpdates) {
          void handleCheckUpdates(true, s.ignoredVersion);
        }
      })
      .catch(() => {});

    api
      .getFilterOptions()
      .then((opts) => setFilters(opts))
      .catch(() => {});

    refreshAccountsAndProfile();
    refreshLocalDownloads();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refreshAccountsAndProfile, refreshLocalDownloads]);

  // Fetch catalog whenever query changes
  const queryRef = useRef(query);
  queryRef.current = query;

  const fetchCatalog = useCallback(async (q: ProductQuery) => {
    setCatalogLoading(true);
    setCatalogError('');
    try {
      const res = await api.searchProducts(q);
      setCatalog(res);
    } catch (e) {
      setCatalogError(String(e));
    } finally {
      setCatalogLoading(false);
    }
  }, []);

  useEffect(() => {
    fetchCatalog(query);
  }, [query, fetchCatalog]);

  const activeAccount = accounts.find((a) => a.active) ?? null;
  const activeAccountKey = activeAccount?.key ?? null;
  const isLoggedIn = Boolean(activeAccount);

  // Close mobile slide-over detail sheet on Escape
  useEffect(() => {
    if (!mobileDetailOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setMobileDetailOpen(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [mobileDetailOpen]);

  function handleNavChange(next: NavDestination) {
    setNav(next);
    if (next === 'browse' && query.sourceMode !== 'paper') {
      setQuery((prev) => ({ ...prev, sourceMode: 'paper', page: 1 }));
    } else if (next === 'curated' && query.sourceMode !== 'smallclass') {
      setQuery((prev) => ({ ...prev, sourceMode: 'smallclass', page: 1 }));
    }
  }

  function handleUpdateQuery(patch: Partial<ProductQuery>, resetPage = true) {
    setQuery((prev) => ({
      ...prev,
      ...patch,
      page: resetPage ? 1 : (patch.page ?? prev.page),
    }));
  }

  function handleResetFilters() {
    setQuery((prev) => ({
      ...INITIAL_QUERY,
      sourceMode: prev.sourceMode,
    }));
  }

  function handleSelectPaper(id: number) {
    setSelectedPaperId(id);
    setMobileDetailOpen(true);
  }

  async function handleSwitchAccount(key: string) {
    try {
      const switched = await api.switchAccount(key);
      if (switched) {
        notify('success', `已切换账号：${switched.nickname}`);
        await refreshAccountsAndProfile();
        fetchCatalog(queryRef.current);
      }
    } catch (e) {
      notify('error', String(e));
    }
  }

  async function handleRemoveAccount(key: string) {
    try {
      const remaining = await api.removeAccount(key);
      setAccounts(remaining);
      await refreshAccountsAndProfile();
      notify('info', '已移除本地保存的账号');
    } catch (e) {
      notify('error', String(e));
    }
  }

  async function handleLogout() {
    try {
      const remaining = await api.logoutCurrent();
      setAccounts(remaining);
      setProfile(null);
      notify('info', '已退出当前账号');
      fetchCatalog(queryRef.current);
    } catch (e) {
      notify('error', String(e));
    }
  }

  async function handleUpdateSettings(next: AppSettings) {
    setSettings(next);
    applyColorScheme(next.theme);
    try {
      const saved = await api.saveSettings(next);
      setSettings(saved);
    } catch (e) {
      notify('error', String(e));
    }
  }

  const showSplitInspector = nav === 'browse' || nav === 'curated' || nav === 'library';

  return (
    <div className="app-shell">
      {/* Desktop / Tablet Translucent Apple Sidebar */}
      <aside className="app-sidebar" aria-label="主导航">
        <div className="sidebar-brand">
          <span className="brand-mark" aria-hidden="true">
            <BookOpen size={18} strokeWidth={2.2} />
          </span>
          <div className="sidebar-brand-text">
            <div className="sidebar-brand-title">菁师帮</div>
            <div className="sidebar-brand-sub">JingshiDesk · Rust</div>
          </div>
        </div>

        <div className="sidebar-section-label">探索题库</div>
        <nav className="sidebar-nav">
          <button
            type="button"
            className={`sidebar-nav-btn ${nav === 'browse' ? 'active' : ''}`}
            onClick={() => handleNavChange('browse')}
          >
            <BookOpen size={17} aria-hidden="true" />
            <span className="sidebar-item-label">题库浏览</span>
          </button>
          <button
            type="button"
            className={`sidebar-nav-btn ${nav === 'curated' ? 'active' : ''}`}
            onClick={() => handleNavChange('curated')}
          >
            <Sparkles size={17} aria-hidden="true" />
            <span className="sidebar-item-label">优选汇编</span>
          </button>
        </nav>

        <div className="sidebar-section-label">我的资料</div>
        <nav className="sidebar-nav">
          <button
            type="button"
            className={`sidebar-nav-btn ${nav === 'library' ? 'active' : ''}`}
            onClick={() => handleNavChange('library')}
          >
            <FolderHeart size={17} aria-hidden="true" />
            <span className="sidebar-item-label">资料库</span>
            {localDownloads.length > 0 && (
              <span className="sidebar-badge tabular-nums">{localDownloads.length}</span>
            )}
          </button>
          <button
            type="button"
            className={`sidebar-nav-btn ${nav === 'account' ? 'active' : ''}`}
            onClick={() => handleNavChange('account')}
          >
            <UserCircle2 size={17} aria-hidden="true" />
            <span className="sidebar-item-label">账户与设置</span>
          </button>
        </nav>

        <div className="sidebar-spacer" />

        <button
          type="button"
          className="sidebar-account-card"
          onClick={() => (isLoggedIn ? handleNavChange('account') : setLoginOpen(true))}
        >
          <span className="avatar-circle">
            {activeAccount?.avatar ? (
              <img src={activeAccount.avatar} alt={activeAccount.nickname} />
            ) : activeAccount ? (
              activeAccount.nickname.slice(0, 1)
            ) : (
              <UserCircle2 size={18} aria-hidden="true" />
            )}
          </span>
          <div className="sidebar-account-meta">
            <div className="sidebar-account-name">
              {activeAccount ? activeAccount.nickname : '点击登录账号'}
            </div>
            <div className="sidebar-account-sub">
              {activeAccount
                ? `${activeAccount.isVip ? 'VIP · ' : ''}会话 ${activeAccount.tokenRemaining}`
                : '免登录浏览中'}
            </div>
          </div>
        </button>
      </aside>

      {/* Main Content + Desktop Split Detail Inspector */}
      <main className="app-workspace">
        <div className="workspace-primary">
          {(nav === 'browse' || nav === 'curated') && (
            <BrowseView
              filters={filters}
              query={query}
              data={catalog}
              loading={catalogLoading}
              error={catalogError}
              selectedId={selectedPaperId}
              onUpdateQuery={handleUpdateQuery}
              onResetFilters={handleResetFilters}
              onRefresh={() => fetchCatalog(query)}
              onSelectPaper={handleSelectPaper}
            />
          )}

          {nav === 'library' && (
            <LibraryView
              accountKey={activeAccountKey}
              localDownloads={localDownloads}
              selectedId={selectedPaperId}
              onRefreshLocal={refreshLocalDownloads}
              onSelectPaper={handleSelectPaper}
              onRequestLogin={() => setLoginOpen(true)}
              notify={notify}
            />
          )}

          {nav === 'account' && (
            <AccountView
              accounts={accounts}
              profile={profile}
              settings={settings}
              systemDark={systemDark}
              onOpenLogin={() => setLoginOpen(true)}
              onSwitchAccount={handleSwitchAccount}
              onRemoveAccount={handleRemoveAccount}
              onLogout={handleLogout}
              onRefreshProfile={refreshAccountsAndProfile}
              onUpdateSettings={handleUpdateSettings}
              onCheckUpdates={() => handleCheckUpdates(false)}
              checkingUpdate={checkingUpdate}
              notify={notify}
            />
          )}
        </div>

        {/* Desktop Wide Split Inspector (>= 1140px) */}
        <aside
          className={`workspace-inspector ${showSplitInspector ? 'has-split' : ''}`}
          aria-label="试卷详情面板"
        >
          <PaperDetailPane
            productId={selectedPaperId}
            accountKey={activeAccountKey}
            onRequestLogin={() => setLoginOpen(true)}
            onDownloaded={refreshLocalDownloads}
            notify={notify}
          />
        </aside>
      </main>

      {/* Narrow / Android Slide-Over Detail Sheet (< 1140px) */}
      {mobileDetailOpen && selectedPaperId !== null && (
        <div
          className="mobile-sheet-backdrop"
          onClick={(e) => {
            if (e.target === e.currentTarget) setMobileDetailOpen(false);
          }}
        >
          <div className="mobile-sheet-panel">
            <PaperDetailPane
              productId={selectedPaperId}
              accountKey={activeAccountKey}
              onRequestLogin={() => setLoginOpen(true)}
              onCloseMobile={() => setMobileDetailOpen(false)}
              onDownloaded={refreshLocalDownloads}
              notify={notify}
            />
          </div>
        </div>
      )}

      {/* Mobile / Narrow Floating iOS Tab Bar (< 840px) */}
      <div className="mobile-tabbar-wrap">
        <nav className="mobile-tabbar" aria-label="底部导航栏">
          <button
            type="button"
            className={`mobile-tab-btn ${nav === 'browse' ? 'active' : ''}`}
            onClick={() => handleNavChange('browse')}
          >
            <BookOpen size={19} aria-hidden="true" />
            <span>题库</span>
          </button>
          <button
            type="button"
            className={`mobile-tab-btn ${nav === 'curated' ? 'active' : ''}`}
            onClick={() => handleNavChange('curated')}
          >
            <Sparkles size={19} aria-hidden="true" />
            <span>优选</span>
          </button>
          <button
            type="button"
            className={`mobile-tab-btn ${nav === 'library' ? 'active' : ''}`}
            onClick={() => handleNavChange('library')}
          >
            <FolderHeart size={19} aria-hidden="true" />
            <span>资料库</span>
          </button>
          <button
            type="button"
            className={`mobile-tab-btn ${nav === 'account' ? 'active' : ''}`}
            onClick={() => handleNavChange('account')}
          >
            <UserCircle2 size={19} aria-hidden="true" />
            <span>账户</span>
          </button>
        </nav>
      </div>

      {/* Native <dialog> Login Modal */}
      <LoginDialog
        open={loginOpen}
        onClose={() => setLoginOpen(false)}
        onSuccess={async (_acct, prof) => {
          setProfile(prof);
          await refreshAccountsAndProfile();
          fetchCatalog(queryRef.current);
        }}
        notify={notify}
      />

      <UpdateDialog
        update={availableUpdate}
        onClose={() => setAvailableUpdate(null)}
        onIgnoreVersion={(ver) => {
          void handleUpdateSettings({ ...settings, ignoredVersion: ver });
          notify('info', `已忽略 v${ver} 提醒，后续可在设置中手动检查`);
        }}
        notify={notify}
      />

      <ToastHost toasts={toasts} />
    </div>
  );
}

export default App;
