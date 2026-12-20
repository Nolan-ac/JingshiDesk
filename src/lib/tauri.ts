import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AccountSummary,
  AppSettings,
  CloudLibraryPage,
  DiagnosticsReport,
  DownloadOutcome,
  DownloadProgress,
  FilterOptions,
  LocalDownloadEntry,
  ProductDetail,
  ProductListResponse,
  ProductQuery,
  UpdateCheckResult,
  UpdateDownloadResult,
  UpdateProgress,
  UserProfile,
  WechatPollResult,
  WechatQrSession,
} from '../types/api';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export const api = {
  getFilterOptions: () => invoke<FilterOptions>('get_filter_options'),
  searchProducts: (query: ProductQuery) =>
    invoke<ProductListResponse>('search_products', { query }),
  getProductDetail: (productId: number) =>
    invoke<ProductDetail>('get_product_detail', { productId }),

  listAccounts: () => invoke<AccountSummary[]>('list_accounts'),
  getCurrentProfile: () => invoke<UserProfile | null>('get_current_profile'),
  startWechatLogin: () => invoke<WechatQrSession>('start_wechat_login'),
  pollWechatLogin: (wechatFlag: string) =>
    invoke<WechatPollResult>('poll_wechat_login', { wechatFlag }),
  sendSmsCode: (phone: string) => invoke<string>('send_sms_code', { phone }),
  loginWithSms: (phone: string, captcha: string) =>
    invoke<[AccountSummary, UserProfile]>('login_with_sms', { phone, captcha }),
  loginWithPassword: (account: string, password: string, rememberAutoRenew: boolean) =>
    invoke<[AccountSummary, UserProfile]>('login_with_password', {
      account,
      password,
      rememberAutoRenew,
    }),
  renewActiveSession: () => invoke<[AccountSummary, UserProfile]>('renew_active_session'),
  loginWithToken: (rawToken: string) =>
    invoke<[AccountSummary, UserProfile]>('login_with_token', { rawToken }),
  switchAccount: (key: string) =>
    invoke<AccountSummary | null>('switch_account', { key }),
  removeAccount: (key: string) =>
    invoke<AccountSummary[]>('remove_account', { key }),
  logoutCurrent: () => invoke<AccountSummary[]>('logout_current'),

  toggleFavorite: (productId: number, collect: boolean) =>
    invoke<boolean>('toggle_favorite', { productId, collect }),
  toggleCart: (productId: number, cartId: number, add: boolean) =>
    invoke<[boolean, number]>('toggle_cart', { productId, cartId, add }),
  fetchCloudLibrary: (tab: string, page: number, limit = 20) =>
    invoke<CloudLibraryPage>('fetch_cloud_library', { tab, page, limit }),

  downloadPaper: (productId: number, formatKey: string, preferPreview = false) =>
    invoke<DownloadOutcome>('download_paper', { productId, formatKey, preferPreview }),
  listLocalDownloads: () => invoke<LocalDownloadEntry[]>('list_local_downloads'),
  deleteLocalDownload: (id: string, deleteFile: boolean) =>
    invoke<LocalDownloadEntry[]>('delete_local_download', { id, deleteFile }),
  openLocalFile: (path: string) => invoke<void>('open_local_file', { path }),
  revealLocalFile: (path: string) => invoke<void>('reveal_local_file', { path }),
  openExternalUrl: (url: string) => invoke<void>('open_external_url', { url }),

  checkForUpdates: () => invoke<UpdateCheckResult>('check_for_updates'),
  downloadUpdatePackage: (info: UpdateCheckResult) =>
    invoke<UpdateDownloadResult>('download_update_package', { info }),
  installUpdatePackage: (path: string) =>
    invoke<void>('install_update_package', { path }),

  getSettings: () => invoke<AppSettings>('get_settings'),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>('save_settings', { settings }),
  clearOfflineCache: () => invoke<void>('clear_offline_cache'),
  getDiagnostics: () => invoke<DiagnosticsReport>('get_diagnostics'),

  onDownloadProgress: (cb: (p: DownloadProgress) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) {
      return Promise.resolve(() => {});
    }
    return listen<DownloadProgress>('download-progress', (ev) => cb(ev.payload));
  },
  onUpdateProgress: (cb: (p: UpdateProgress) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) {
      return Promise.resolve(() => {});
    }
    return listen<UpdateProgress>('update-download-progress', (ev) => cb(ev.payload));
  },
};

export function formatBytes(bytes: number): string {
  if (bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const val = bytes / 1024 ** idx;
  return `${val >= 100 || idx === 0 ? Math.round(val) : val.toFixed(1)} ${units[idx]}`;
}

export function formatRelativeTime(unixSeconds: number | null | undefined): string {
  if (!unixSeconds) return '';
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSeconds);
  if (diff < 60) return '刚刚';
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  const d = new Date(unixSeconds * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(
    d.getDate(),
  ).padStart(2, '0')}`;
}

const SUBJECT_META: Record<string, { short: string; color: string }> = {
  语文: { short: '语', color: '#D97706' },
  数学: { short: '数', color: '#007AFF' },
  英语: { short: '英', color: '#AF52DE' },
  物理: { short: '物', color: '#0284C7' },
  化学: { short: '化', color: '#5856D6' },
  生物: { short: '生', color: '#34C759' },
  政治: { short: '政', color: '#FF3B30' },
  道法: { short: '道', color: '#FF3B30' },
  历史: { short: '史', color: '#FF9500' },
  地理: { short: '地', color: '#0D9488' },
  综合: { short: '综', color: '#6366F1' },
};

export function getSubjectBadge(subject: string): { short: string; color: string } {
  if (SUBJECT_META[subject]) return SUBJECT_META[subject];
  const short = (subject || '卷').slice(0, 1);
  return { short, color: '#007AFF' };
}
