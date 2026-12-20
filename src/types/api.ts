export interface FilterOptions {
  city_name: string;
  platform_name: string;
  grades: string[];
  subjects: string[];
  exam_types: string[];
  years: string[];
  districts: string[];
}

export interface ProductQuery {
  page: number;
  limit: number;
  keyword: string;
  storeSubject: string;
  storeGrade: string;
  storeType: string;
  storeYear: string;
  district: string;
  selectOrder: string;
  includeAssembly: boolean;
  onlyDownloadable: boolean;
  sourceMode: 'paper' | 'smallclass';
}

export interface ProductItem {
  id: number;
  store_name: string;
  price: number;
  add_time: string;
  browse: number;
  sales: number;
  upload_num: number;
  upload_people: string;
  store_type: string;
  store_subject: string;
  store_grade: string;
  district: string;
  file_num: number;
  have_answer: string;
  all_type: string;
  intersection: string;
  is_vipfree: boolean;
  svip_free: boolean;
  is_hot: boolean;
  is_quality: boolean;
  is_official: boolean;
  is_have_audio: boolean;
  is_have_video: boolean;
  if_collect: boolean;
  if_download: boolean;
  is_pay: boolean;
  if_gocat: boolean;
  cart_id: number;
  count: number;
}

export interface ProductListResponse {
  items: ProductItem[];
  total: number;
  page: number;
  limit: number;
  fromCache: boolean;
  cachedAt: number | null;
}

export type EntitlementKind = 'free' | 'purchased' | 'entitled' | 'requires_purchase';

export interface FileFormatOption {
  key: string;
  label: string;
  ext: string;
  available: boolean;
}

export interface ProductDetail {
  id: number;
  storeName: string;
  price: number;
  addTime: string;
  browse: number;
  uploadNum: number;
  uploadPeople: string;
  storeGrade: string;
  storeSubject: string;
  storeType: string;
  paperType: string;
  district: string;
  haveAnswer: string;
  intersection: string;
  fileNum: number;
  isVipfree: boolean;
  svipFree: boolean;
  isQuality: boolean;
  isHot: boolean;
  ifCollect: boolean;
  ifDownload: boolean;
  isPay: boolean;
  ifGocat: boolean;
  cartId: number;
  canDownload: boolean;
  entitlement: EntitlementKind;
  formats: FileFormatOption[];
  hasBaidu: boolean;
  listenUrl: string;
  officialWebUrl: string;
  fromCache: boolean;
  cachedAt: number | null;
}

export interface QuotaSummary {
  freeDayUsed: number;
  freeDayLimit: number;
  freeYearUsed: number;
  freeYearLimit: number;
  paidRemaining: number;
  rawFreeHint: string;
  rawPaidHint: string;
}

export interface UserProfile {
  uid: number;
  nickname: string;
  phone: string;
  avatar: string;
  isVip: boolean;
  vipName: string;
  vipEndTime: string;
  cartCount: number;
  unreadMessages: number;
  quota: QuotaSummary;
}

export interface AccountSummary {
  key: string;
  uid: number;
  nickname: string;
  phoneMasked: string;
  avatar: string;
  isVip: boolean;
  vipName: string;
  source: string;
  lastLoginAt: number;
  active: boolean;
  tokenExpired: boolean;
  tokenRemaining: string;
  autoRenewEnabled: boolean;
}

export interface WechatQrSession {
  qrUrl: string;
  wechatFlag: string;
}

export interface WechatPollResult {
  loggedIn: boolean;
  account: AccountSummary | null;
  profile: UserProfile | null;
}

export interface DownloadOutcome {
  kind: 'file' | 'baidu';
  localPath: string | null;
  fileName: string | null;
  sizeBytes: number;
  baiduUrl: string | null;
  baiduPw: string | null;
  message: string;
}

export interface DownloadProgress {
  productId: number;
  formatKey: string;
  downloaded: number;
  total: number | null;
  percent: number | null;
}

export interface LocalDownloadEntry {
  id: string;
  productId: number;
  storeName: string;
  storeSubject: string;
  storeType: string;
  district: string;
  formatKey: string;
  formatLabel: string;
  fileName: string;
  localPath: string;
  sizeBytes: number;
  downloadedAt: number;
  exists: boolean;
}

export interface CloudLibraryPage {
  tab: string;
  items: ProductItem[];
  total: number;
  page: number;
}

export interface AppSettings {
  downloadDir: string;
  defaultGrade: string;
  defaultSubject: string;
  theme: 'system' | 'light' | 'dark';
  autoCheckUpdates: boolean;
  ignoredVersion: string;
}

export interface DiagnosticsReport {
  platform: string;
  appVersion: string;
  updateChannel: string;
  apiReachable: boolean;
  apiLatencyMs: number;
  appDataDir: string;
  downloadDir: string;
  savedAccounts: number;
  cachedQueries: number;
  cachedDetails: number;
  localDownloads: number;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  source: 'r2' | 'github' | string;
  platform: string;
  releasedAt: string;
  releaseUrl: string;
  releaseNotes: string;
  downloadUrl: string;
  fileName: string;
  sizeBytes: number;
  sha256: string;
}

export interface UpdateDownloadResult {
  localPath: string;
  fileName: string;
  sizeBytes: number;
  sha256: string;
  verified: boolean;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
  percent: number | null;
}
