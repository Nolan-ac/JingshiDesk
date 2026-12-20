import { useEffect, useRef, useState } from 'react';
import {
  ChevronLeft,
  ChevronRight,
  Download,
  Eye,
  Filter,
  Loader2,
  RefreshCw,
  RotateCcw,
  Search,
  SlidersHorizontal,
  Sparkles,
  Volume2,
  X,
} from 'lucide-react';
import { formatRelativeTime, getSubjectBadge } from '../lib/tauri';
import type { FilterOptions, ProductItem, ProductListResponse, ProductQuery } from '../types/api';

const STAGES: { label: string; grades: string[] }[] = [
  { label: '全部学段', grades: [] },
  { label: '高中', grades: ['高三', '高二', '高一'] },
  { label: '初中', grades: ['初三', '初二', '初一'] },
  { label: '小学', grades: ['六年级', '五年级', '四年级', '三年级', '二年级', '一年级'] },
];

const SORT_OPTIONS = [
  { value: '', label: '综合' },
  { value: 'add_time', label: '最新' },
  { value: 'upload_num', label: '下载' },
  { value: 'browse', label: '浏览' },
];

interface BrowseViewProps {
  filters: FilterOptions;
  query: ProductQuery;
  data: ProductListResponse | null;
  loading: boolean;
  error: string;
  selectedId: number | null;
  onUpdateQuery: (patch: Partial<ProductQuery>, resetPage?: boolean) => void;
  onResetFilters: () => void;
  onRefresh: () => void;
  onSelectPaper: (id: number) => void;
}

export function BrowseView({
  filters,
  query,
  data,
  loading,
  error,
  selectedId,
  onUpdateQuery,
  onResetFilters,
  onRefresh,
  onSelectPaper,
}: BrowseViewProps) {
  const [keywordDraft, setKeywordDraft] = useState(query.keyword);
  const [recentSearches, setRecentSearches] = useState<string[]>(() => {
    try {
      const raw = JSON.parse(localStorage.getItem('jsb_recent_searches_v1') || '[]');
      return Array.isArray(raw) ? raw.filter((x): x is string => typeof x === 'string').slice(0, 8) : [];
    } catch {
      return [];
    }
  });
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [stageIdx, setStageIdx] = useState(0);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setKeywordDraft(query.keyword);
  }, [query.keyword]);

  // Global "/" shortcut focuses Spotlight search bar
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key === '/' &&
        document.activeElement?.tagName !== 'INPUT' &&
        document.activeElement?.tagName !== 'TEXTAREA'
      ) {
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const activeFilterCount = [
    query.storeGrade,
    query.storeSubject,
    query.storeType,
    query.storeYear,
    query.district,
    query.selectOrder,
    query.onlyDownloadable ? '1' : '',
  ].filter(Boolean).length;

  const visibleGrades =
    stageIdx === 0 ? filters.grades : STAGES[stageIdx].grades;

  const totalPages = data ? Math.max(1, Math.ceil(data.total / Math.max(1, data.limit))) : 1;

  function recordSearch(kw: string) {
    const clean = kw.trim();
    if (!clean) return;
    setRecentSearches((prev) => {
      const next = [clean, ...prev.filter((k) => k !== clean)].slice(0, 8);
      try {
        localStorage.setItem('jsb_recent_searches_v1', JSON.stringify(next));
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  }

  function handleSearchSubmit(e: React.FormEvent) {
    e.preventDefault();
    const clean = keywordDraft.trim();
    recordSearch(clean);
    onUpdateQuery({ keyword: clean }, true);
  }

  function handleSearchKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === 'Enter') {
      e.preventDefault();
      if (e.nativeEvent.isComposing || e.keyCode === 229) return;
      e.currentTarget.form?.requestSubmit();
    }
  }

  function renderEntitlementBadge(item: ProductItem) {
    if (item.is_pay) {
      return <span className="pill-tag pill-owned">已购</span>;
    }
    if (item.price <= 0) {
      return <span className="pill-tag pill-free">免费</span>;
    }
    if (item.if_download) {
      return <span className="pill-tag pill-vip">可下载</span>;
    }
    return <span className="pill-tag pill-paid tabular-nums">¥{item.price.toFixed(0)}</span>;
  }

  return (
    <div className="page-scroll">
      <div className="page-inner">
        <header className="page-header">
          <div>
            <h1 className="page-title">
              {query.sourceMode === 'smallclass' ? '精选优选' : filters.platform_name || '北京题库'}
            </h1>
            <div className="page-subtitle">
              {query.sourceMode === 'smallclass'
                ? '按专题与知识点整理的优选汇编试卷'
                : `${filters.city_name || '北京'}中小学真题、期中期末与模考试卷`}
            </div>
          </div>

          <div className="header-actions">
            <div className="segmented" role="tablist" aria-label="资源分类">
              <button
                type="button"
                role="tab"
                aria-selected={query.sourceMode === 'paper'}
                className={query.sourceMode === 'paper' ? 'active' : ''}
                onClick={() => onUpdateQuery({ sourceMode: 'paper' }, true)}
              >
                全部试卷
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={query.sourceMode === 'smallclass'}
                className={query.sourceMode === 'smallclass' ? 'active' : ''}
                onClick={() => onUpdateQuery({ sourceMode: 'smallclass' }, true)}
              >
                优选汇编
              </button>
            </div>
            <button
              type="button"
              className="icon-btn"
              aria-label="刷新试卷列表"
              title="刷新试卷列表"
              onClick={onRefresh}
              disabled={loading}
            >
              <RefreshCw size={17} className={loading ? 'spin' : ''} aria-hidden="true" />
            </button>
          </div>
        </header>

        {/* Spotlight-style Search Bar (IME-safe) */}
        <form className="search-bar-form" onSubmit={handleSearchSubmit} role="search">
          <label htmlFor="paper-search-input" className="visually-hidden">
            搜索试卷关键词
          </label>
          <div className="search-input-shell">
            <Search size={17} className="search-icon" aria-hidden="true" />
            <input
              ref={searchInputRef}
              id="paper-search-input"
              type="search"
              placeholder="搜索试卷名称、学校、年份或知识点…（按 / 聚焦）"
              value={keywordDraft}
              onChange={(e) => setKeywordDraft(e.target.value)}
              onKeyDown={handleSearchKeyDown}
            />
            {keywordDraft && (
              <button
                type="button"
                className="icon-btn"
                style={{ width: 26, height: 26, minBlockSize: 26, minInlineSize: 26 }}
                aria-label="清空搜索词"
                onClick={() => {
                  setKeywordDraft('');
                  onUpdateQuery({ keyword: '' }, true);
                }}
              >
                <X size={14} aria-hidden="true" />
              </button>
            )}
          </div>
          <button
            type="button"
            className={filtersOpen || activeFilterCount > 0 ? 'btn-tinted' : 'btn-subtle'}
            aria-expanded={filtersOpen}
            onClick={() => setFiltersOpen((o) => !o)}
          >
            <SlidersHorizontal size={15} aria-hidden="true" />
            <span>筛选</span>
            {activeFilterCount > 0 && (
              <span className="pill-tag pill-owned tabular-nums" style={{ padding: '0 6px' }}>
                {activeFilterCount}
              </span>
            )}
          </button>
          <button type="submit" className="btn-primary">
            搜索
          </button>
        </form>

        {/* Recent Search Chips */}
        {recentSearches.length > 0 && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
            <span style={{ fontSize: 11.5, color: 'var(--label-tertiary)' }}>最近搜索：</span>
            {recentSearches.map((kw) => (
              <button
                key={kw}
                type="button"
                className={`chip ${query.keyword === kw ? 'selected' : ''}`}
                style={{ minBlockSize: 24, padding: '2px 9px', fontSize: 11.5 }}
                onClick={() => {
                  setKeywordDraft(kw);
                  onUpdateQuery({ keyword: kw }, true);
                }}
              >
                {kw}
              </button>
            ))}
            <button
              type="button"
              style={{
                minBlockSize: 24,
                minInlineSize: 'auto',
                padding: '2px 6px',
                fontSize: 11.5,
                color: 'var(--label-tertiary)',
              }}
              onClick={() => {
                setRecentSearches([]);
                try {
                  localStorage.removeItem('jsb_recent_searches_v1');
                } catch {}
              }}
            >
              清空
            </button>
          </div>
        )}

        {/* Quick Subject Strip */}
        <div className="chip-wrap" role="group" aria-label="快速学科筛选">
          <button
            type="button"
            className={`chip ${query.storeSubject === '' ? 'selected' : ''}`}
            onClick={() => onUpdateQuery({ storeSubject: '' }, true)}
          >
            全部学科
          </button>
          {filters.subjects.map((subj) => {
            const b = getSubjectBadge(subj);
            return (
              <button
                key={subj}
                type="button"
                className={`chip ${query.storeSubject === subj ? 'selected' : ''}`}
                onClick={() =>
                  onUpdateQuery({ storeSubject: query.storeSubject === subj ? '' : subj }, true)
                }
              >
                <span className="chip-dot" style={{ background: b.color }} aria-hidden="true" />
                {subj}
              </button>
            );
          })}
        </div>

        {/* Collapsible Full Filter Panel (MyXLF inspired) */}
        {filtersOpen && (
          <section className="filter-drawer" aria-label="高级多维筛选">
            <div className="filter-row">
              <div className="filter-row-label">学段</div>
              <div className="chip-wrap">
                {STAGES.map((st, idx) => (
                  <button
                    key={st.label}
                    type="button"
                    className={`chip ${stageIdx === idx ? 'selected' : ''}`}
                    onClick={() => {
                      setStageIdx(idx);
                      if (idx === 0) {
                        onUpdateQuery({ storeGrade: '' }, true);
                      } else if (!st.grades.includes(query.storeGrade)) {
                        onUpdateQuery({ storeGrade: '' }, true);
                      }
                    }}
                  >
                    {st.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="filter-row">
              <div className="filter-row-label">年级</div>
              <div className="chip-wrap">
                <button
                  type="button"
                  className={`chip ${query.storeGrade === '' ? 'selected' : ''}`}
                  onClick={() => onUpdateQuery({ storeGrade: '' }, true)}
                >
                  全部
                </button>
                {visibleGrades.map((g) => (
                  <button
                    key={g}
                    type="button"
                    className={`chip ${query.storeGrade === g ? 'selected' : ''}`}
                    onClick={() =>
                      onUpdateQuery({ storeGrade: query.storeGrade === g ? '' : g }, true)
                    }
                  >
                    {g}
                  </button>
                ))}
              </div>
            </div>

            <div className="filter-row">
              <div className="filter-row-label">类别</div>
              <div className="chip-wrap">
                <button
                  type="button"
                  className={`chip ${query.storeType === '' ? 'selected' : ''}`}
                  onClick={() => onUpdateQuery({ storeType: '' }, true)}
                >
                  全部
                </button>
                {filters.exam_types.map((t) => (
                  <button
                    key={t}
                    type="button"
                    className={`chip ${query.storeType === t ? 'selected' : ''}`}
                    onClick={() =>
                      onUpdateQuery({ storeType: query.storeType === t ? '' : t }, true)
                    }
                  >
                    {t}
                  </button>
                ))}
              </div>
            </div>

            <div className="filter-row">
              <div className="filter-row-label">年份</div>
              <div className="chip-wrap">
                <button
                  type="button"
                  className={`chip ${query.storeYear === '' ? 'selected' : ''}`}
                  onClick={() => onUpdateQuery({ storeYear: '' }, true)}
                >
                  全部
                </button>
                {filters.years.slice(0, 12).map((y) => (
                  <button
                    key={y}
                    type="button"
                    className={`chip tabular-nums ${query.storeYear === y ? 'selected' : ''}`}
                    onClick={() =>
                      onUpdateQuery({ storeYear: query.storeYear === y ? '' : y }, true)
                    }
                  >
                    {y}
                  </button>
                ))}
              </div>
            </div>

            {query.sourceMode === 'paper' && (
              <div className="filter-row">
                <div className="filter-row-label">城区</div>
                <div className="chip-wrap">
                  <button
                    type="button"
                    className={`chip ${query.district === '' ? 'selected' : ''}`}
                    onClick={() => onUpdateQuery({ district: '' }, true)}
                  >
                    全{filters.city_name || '北京'}
                  </button>
                  {filters.districts.map((d) => (
                    <button
                      key={d}
                      type="button"
                      className={`chip ${query.district === d ? 'selected' : ''}`}
                      onClick={() =>
                        onUpdateQuery({ district: query.district === d ? '' : d }, true)
                      }
                    >
                      {d}
                    </button>
                  ))}
                </div>
              </div>
            )}

            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: 10,
                flexWrap: 'wrap',
                paddingTop: 8,
                borderTop: '1px solid var(--separator)',
              }}
            >
              <label
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 8,
                  fontSize: 13,
                  cursor: 'pointer',
                }}
              >
                <input
                  type="checkbox"
                  checked={query.onlyDownloadable}
                  onChange={(e) => onUpdateQuery({ onlyDownloadable: e.target.checked }, true)}
                  style={{ accentColor: 'var(--apple-blue)', width: 16, height: 16 }}
                />
                <span>仅看当前账号可直接下载（免费 / 已购 / 会员权益）</span>
              </label>
              <button type="button" className="btn-subtle" onClick={onResetFilters}>
                <RotateCcw size={13} aria-hidden="true" /> 重置全部筛选
              </button>
            </div>
          </section>
        )}

        {/* Toolbar: Result count + Apple Sort Segmented Control */}
        <div className="list-toolbar">
          <div className="toolbar-left">
            <Filter size={13} aria-hidden="true" />
            <span className="tabular-nums">
              {data ? `共 ${data.total.toLocaleString()} 份试卷` : loading ? '正在查询…' : '等待查询'}
            </span>
            {activeFilterCount > 0 && (
              <button
                type="button"
                className="chip"
                style={{ padding: '2px 9px', minBlockSize: 24, fontSize: 11.5 }}
                onClick={onResetFilters}
              >
                清除筛选
              </button>
            )}
          </div>

          <div className="segmented" role="group" aria-label="排序方式">
            {SORT_OPTIONS.map((opt) => (
              <button
                key={opt.value || 'default'}
                type="button"
                className={query.selectOrder === opt.value ? 'active' : ''}
                onClick={() => onUpdateQuery({ selectOrder: opt.value }, true)}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>

        {data?.fromCache && (
          <div className="offline-banner">
            当前展示离线缓存结果（保存于 {formatRelativeTime(data.cachedAt)}），网络恢复后点击刷新同步最新题库。
          </div>
        )}

        {/* Paper List */}
        {loading && !data ? (
          <div className="paper-list-card">
            <div className="empty-state">
              <Loader2 size={24} className="spin" style={{ color: 'var(--apple-blue)' }} />
              <div>正在连接菁师帮题库…</div>
            </div>
          </div>
        ) : error && !data ? (
          <div className="paper-list-card">
            <div className="empty-state">
              <div style={{ color: 'var(--apple-red)', fontWeight: 600 }}>加载题库失败</div>
              <div style={{ fontSize: 12.5 }}>{error}</div>
              <button type="button" className="btn-tinted" onClick={onRefresh}>
                重试
              </button>
            </div>
          </div>
        ) : data && data.items.length === 0 ? (
          <div className="paper-list-card">
            <div className="empty-state">
              <div className="empty-icon">
                <Search size={22} aria-hidden="true" />
              </div>
              <div style={{ fontWeight: 600, color: 'var(--label-primary)' }}>没有匹配的试卷</div>
              <div style={{ fontSize: 12.5 }}>试试放宽年级、城区或关键词条件</div>
              {activeFilterCount > 0 && (
                <button type="button" className="btn-tinted" onClick={onResetFilters}>
                  重置筛选条件
                </button>
              )}
            </div>
          </div>
        ) : (
          <div className="paper-list-card" role="list" aria-label="试卷列表">
            {data?.items.map((item) => {
              const badge = getSubjectBadge(item.store_subject);
              const isSelected = selectedId === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="listitem"
                  className={`paper-row ${isSelected ? 'selected' : ''}`}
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
                      {item.have_answer && (
                        <span className="pill-tag pill-neutral">{item.have_answer}</span>
                      )}
                      {item.is_vipfree && <span className="pill-tag pill-vip">VIP免</span>}
                      {item.is_quality && (
                        <span className="pill-tag pill-neutral">
                          <Sparkles size={10} aria-hidden="true" /> 优选
                        </span>
                      )}
                      {item.is_have_audio && (
                        <span className="pill-tag pill-neutral">
                          <Volume2 size={10} aria-hidden="true" /> 听力
                        </span>
                      )}
                    </div>
                  </div>

                  <div className="paper-trailing">
                    {renderEntitlementBadge(item)}
                    <div
                      className="tabular-nums"
                      style={{
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 8,
                        fontSize: 11,
                        color: 'var(--label-tertiary)',
                      }}
                    >
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 3 }}>
                        <Eye size={11} aria-hidden="true" /> {item.browse}
                      </span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 3 }}>
                        <Download size={11} aria-hidden="true" /> {item.upload_num}
                      </span>
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        )}

        {/* Pagination */}
        {data && data.total > data.limit && (
          <nav className="pagination-bar" aria-label="分页导航">
            <button
              type="button"
              className="btn-subtle"
              disabled={query.page <= 1 || loading}
              onClick={() => onUpdateQuery({ page: query.page - 1 }, false)}
            >
              <ChevronLeft size={15} aria-hidden="true" /> 上一页
            </button>
            <span className="tabular-nums" style={{ fontSize: 12.5, color: 'var(--label-secondary)' }}>
              第 {query.page} / {totalPages} 页
            </span>
            <button
              type="button"
              className="btn-subtle"
              disabled={query.page >= totalPages || loading}
              onClick={() => onUpdateQuery({ page: query.page + 1 }, false)}
            >
              下一页 <ChevronRight size={15} aria-hidden="true" />
            </button>
          </nav>
        )}
      </div>
    </div>
  );
}
