import { useCallback, useEffect, useRef, useState } from 'react';
import { Eye, EyeOff, KeyRound, Loader2, Lock, QrCode, RefreshCw, Smartphone, X } from 'lucide-react';
import { api } from '../lib/tauri';
import type { AccountSummary, UserProfile, WechatQrSession } from '../types/api';

type LoginTab = 'password' | 'wechat' | 'sms' | 'token';

interface LoginDialogProps {
  open: boolean;
  onClose: () => void;
  onSuccess: (account: AccountSummary, profile: UserProfile) => void;
  notify: (kind: 'info' | 'success' | 'error', text: string) => void;
}

export function LoginDialog({ open, onClose, onSuccess, notify }: LoginDialogProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const [tab, setTab] = useState<LoginTab>('password');

  // Password login state
  const [pwdAccount, setPwdAccount] = useState('');
  const [pwdValue, setPwdValue] = useState('');
  const [showPwd, setShowPwd] = useState(false);
  const [rememberAutoRenew, setRememberAutoRenew] = useState(true);

  // WeChat QR state
  const [qr, setQr] = useState<WechatQrSession | null>(null);
  const [qrLoading, setQrLoading] = useState(false);
  const [qrError, setQrError] = useState('');

  // SMS state
  const [phone, setPhone] = useState('');
  const [captcha, setCaptcha] = useState('');
  const [agreed, setAgreed] = useState(true);
  const [countdown, setCountdown] = useState(0);
  const [submitting, setSubmitting] = useState(false);

  // Token import state
  const [rawToken, setRawToken] = useState('');

  // Sync native <dialog> showModal / close cleanly
  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;
    if (open && !dlg.open) {
      dlg.showModal();
    } else if (!open && dlg.open) {
      dlg.close();
    }
  }, [open]);

  // Fallback click-outside dismiss for runtimes lacking closedby="any"
  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg || 'closedBy' in HTMLDialogElement.prototype) return;
    let pressedOutside = false;
    const isOutside = (e: PointerEvent) => {
      const r = dlg.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    const onDown = (e: PointerEvent) => {
      pressedOutside = isOutside(e);
    };
    const onUp = (e: PointerEvent) => {
      if (pressedOutside && isOutside(e)) {
        dlg.close();
      }
    };
    dlg.addEventListener('pointerdown', onDown);
    dlg.addEventListener('pointerup', onUp);
    return () => {
      dlg.removeEventListener('pointerdown', onDown);
      dlg.removeEventListener('pointerup', onUp);
    };
  }, []);

  const loadWechatQr = useCallback(async () => {
    setQrLoading(true);
    setQrError('');
    try {
      const session = await api.startWechatLogin();
      setQr(session);
    } catch (e) {
      setQrError(String(e));
    } finally {
      setQrLoading(false);
    }
  }, []);

  // Trigger QR fetch when opening WeChat tab
  useEffect(() => {
    if (!open || tab !== 'wechat') return;
    loadWechatQr();
  }, [open, tab, loadWechatQr]);

  // Poll official WeChat PC auth status every 2.2s
  useEffect(() => {
    if (!open || tab !== 'wechat' || !qr?.wechatFlag) return;
    let cancelled = false;
    const timer = window.setInterval(async () => {
      if (cancelled) return;
      try {
        const res = await api.pollWechatLogin(qr.wechatFlag);
        if (!cancelled && res.loggedIn && res.account && res.profile) {
          window.clearInterval(timer);
          notify('success', `欢迎回来，${res.account.nickname}`);
          onSuccess(res.account, res.profile);
          onClose();
        }
      } catch {
        // Keep polling quietly until user scans or refreshes
      }
    }, 2200);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [open, tab, qr, notify, onSuccess, onClose]);

  // SMS resend countdown
  useEffect(() => {
    if (countdown <= 0) return;
    const t = window.setInterval(() => setCountdown((c) => Math.max(0, c - 1)), 1000);
    return () => window.clearInterval(t);
  }, [countdown]);

  async function handlePasswordSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!pwdAccount.trim() || !pwdValue) {
      notify('error', '请输入手机号和登录密码');
      return;
    }
    setSubmitting(true);
    try {
      const [acct, profile] = await api.loginWithPassword(
        pwdAccount.trim(),
        pwdValue,
        rememberAutoRenew,
      );
      notify(
        'success',
        rememberAutoRenew
          ? `登录成功，已为 ${acct.nickname} 开启到期自动续登`
          : `登录成功，欢迎 ${acct.nickname}`,
      );
      setPwdValue('');
      onSuccess(acct, profile);
      onClose();
    } catch (err) {
      notify('error', String(err));
    } finally {
      setSubmitting(false);
    }
  }

  async function handleSendSms() {
    if (!agreed) {
      notify('error', '请先同意菁师帮官方服务协议');
      return;
    }
    if (!/^\d{11}$/.test(phone.trim())) {
      notify('error', '请输入 11 位手机号码');
      return;
    }
    try {
      const msg = await api.sendSmsCode(phone.trim());
      notify('success', msg);
      setCountdown(60);
    } catch (e) {
      notify('error', String(e));
    }
  }

  async function handleSmsSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!agreed) {
      notify('error', '请先同意菁师帮官方服务协议');
      return;
    }
    if (!/^\d{11}$/.test(phone.trim()) || captcha.trim().length < 4) {
      notify('error', '请输入完整手机号与短信验证码');
      return;
    }
    setSubmitting(true);
    try {
      const [acct, profile] = await api.loginWithSms(phone.trim(), captcha.trim());
      notify('success', `登录成功，欢迎 ${acct.nickname}`);
      onSuccess(acct, profile);
      onClose();
    } catch (err) {
      notify('error', String(err));
    } finally {
      setSubmitting(false);
    }
  }

  async function handleTokenSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!rawToken.trim()) {
      notify('error', '请粘贴完整的登录令牌');
      return;
    }
    setSubmitting(true);
    try {
      const [acct, profile] = await api.loginWithToken(rawToken.trim());
      notify('success', `令牌验证成功，已登录 ${acct.nickname}`);
      setRawToken('');
      onSuccess(acct, profile);
      onClose();
    } catch (err) {
      notify('error', String(err));
    } finally {
      setSubmitting(false);
    }
  }

  function handleImeSafeKeyDown(
    e: React.KeyboardEvent<HTMLInputElement>,
    form: HTMLFormElement | null,
  ) {
    if (e.key === 'Enter') {
      e.preventDefault();
      if (e.nativeEvent.isComposing || e.keyCode === 229) return;
      form?.requestSubmit();
    }
  }

  return (
    <dialog
      ref={dialogRef}
      className="apple-dialog"
      aria-labelledby="login-dialog-title"
      {...({ closedby: 'any' } as Record<string, unknown>)}
      onClose={() => {
        if (dialogRef.current) dialogRef.current.returnValue = '';
        onClose();
      }}
    >
      <div className="dialog-head">
        <h1 id="login-dialog-title">登录菁师帮账号</h1>
        <button
          type="button"
          className="icon-btn"
          aria-label="关闭登录窗口"
          onClick={onClose}
        >
          <X size={18} aria-hidden="true" />
        </button>
      </div>

      <div className="dialog-body">
        <div className="segmented" role="tablist" aria-label="登录方式" style={{ width: '100%' }}>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'password'}
            className={tab === 'password' ? 'active' : ''}
            style={{ flex: 1, paddingInline: 6 }}
            onClick={() => setTab('password')}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
              <Lock size={13} aria-hidden="true" /> 密码
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'wechat'}
            className={tab === 'wechat' ? 'active' : ''}
            style={{ flex: 1, paddingInline: 6 }}
            onClick={() => setTab('wechat')}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
              <QrCode size={13} aria-hidden="true" /> 微信
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'sms'}
            className={tab === 'sms' ? 'active' : ''}
            style={{ flex: 1, paddingInline: 6 }}
            onClick={() => setTab('sms')}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
              <Smartphone size={13} aria-hidden="true" /> 短信
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'token'}
            className={tab === 'token' ? 'active' : ''}
            style={{ flex: 1, paddingInline: 6 }}
            onClick={() => setTab('token')}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
              <KeyRound size={13} aria-hidden="true" /> 令牌
            </span>
          </button>
        </div>

        {tab === 'password' && (
          <form onSubmit={handlePasswordSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div>
              <label htmlFor="pwd-account" style={{ display: 'block', fontSize: 12.5, fontWeight: 600, marginBottom: 5 }}>
                绑定手机号
              </label>
              <input
                id="pwd-account"
                className="text-input"
                type="tel"
                inputMode="numeric"
                autoComplete="username"
                placeholder="请输入 11 位手机号"
                value={pwdAccount}
                onChange={(e) => setPwdAccount(e.target.value.trim())}
                autoFocus
              />
            </div>

            <div>
              <label htmlFor="pwd-secret" style={{ display: 'block', fontSize: 12.5, fontWeight: 600, marginBottom: 5 }}>
                登录密码
              </label>
              <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                <input
                  id="pwd-secret"
                  className="text-input"
                  type={showPwd ? 'text' : 'password'}
                  autoComplete="current-password"
                  placeholder="请输入 6–16 位字母数字密码"
                  value={pwdValue}
                  onChange={(e) => setPwdValue(e.target.value)}
                  onKeyDown={(e) => handleImeSafeKeyDown(e, e.currentTarget.form)}
                />
                <button
                  type="button"
                  className="icon-btn"
                  aria-label={showPwd ? '隐藏密码' : '显示密码'}
                  onClick={() => setShowPwd((v) => !v)}
                >
                  {showPwd ? <EyeOff size={16} aria-hidden="true" /> : <Eye size={16} aria-hidden="true" />}
                </button>
              </div>
            </div>

            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 12.5, color: 'var(--label-secondary)', cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={rememberAutoRenew}
                onChange={(e) => setRememberAutoRenew(e.target.checked)}
                style={{ accentColor: 'var(--apple-blue)', width: 16, height: 16 }}
              />
              <span>记住登录凭证，会话过期时自动静默续登（长期不掉线）</span>
            </label>

            <button type="submit" className="btn-primary" disabled={submitting}>
              {submitting ? <Loader2 size={15} className="spin" aria-hidden="true" /> : null}
              密码登录并持久化
            </button>

            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontSize: 12, color: 'var(--label-tertiary)' }}>
              <span>通过官方 /api/login 认证</span>
              <button
                type="button"
                style={{ minBlockSize: 24, minInlineSize: 'auto', padding: '2px 4px', color: 'var(--apple-blue)', fontSize: 12 }}
                onClick={() =>
                  api
                    .openExternalUrl('https://www.jingshibang.com/retrieve_password')
                    .catch((e) => notify('error', String(e)))
                }
              >
                去官网设置 / 重置密码
              </button>
            </div>
          </form>
        )}

        {tab === 'wechat' && (
          <div style={{ textAlign: 'center', display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div className="qr-frame">
              {qrLoading ? (
                <Loader2 size={28} className="spin" style={{ color: 'var(--apple-blue)' }} />
              ) : qr?.qrUrl ? (
                <img src={qr.qrUrl} alt="菁师帮官方微信登录二维码" />
              ) : (
                <span style={{ fontSize: 12, color: 'var(--label-secondary)', padding: 10 }}>
                  {qrError || '未能加载二维码'}
                </span>
              )}
            </div>
            <div style={{ fontSize: 13, color: 'var(--label-secondary)' }}>
              使用微信扫描上方官方二维码，确认后将自动保存登录态并支持多账号持久化切换。
            </div>
            <div style={{ display: 'flex', justifyContent: 'center' }}>
              <button
                type="button"
                className="btn-subtle"
                onClick={loadWechatQr}
                disabled={qrLoading}
              >
                <RefreshCw size={14} className={qrLoading ? 'spin' : ''} aria-hidden="true" />
                刷新二维码
              </button>
            </div>
          </div>
        )}

        {tab === 'sms' && (
          <form onSubmit={handleSmsSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div>
              <label htmlFor="sms-phone" style={{ display: 'block', fontSize: 12.5, fontWeight: 600, marginBottom: 5 }}>
                手机号码
              </label>
              <input
                id="sms-phone"
                className="text-input"
                type="tel"
                inputMode="numeric"
                autoComplete="tel"
                maxLength={11}
                placeholder="请输入 11 位手机号"
                value={phone}
                onChange={(e) => setPhone(e.target.value.replace(/\D/g, ''))}
              />
            </div>

            <div>
              <label htmlFor="sms-code" style={{ display: 'block', fontSize: 12.5, fontWeight: 600, marginBottom: 5 }}>
                短信验证码
              </label>
              <div style={{ display: 'flex', gap: 8 }}>
                <input
                  id="sms-code"
                  className="text-input"
                  type="text"
                  inputMode="numeric"
                  autoComplete="one-time-code"
                  placeholder="请输入验证码"
                  value={captcha}
                  onChange={(e) => setCaptcha(e.target.value.trim())}
                  onKeyDown={(e) => handleImeSafeKeyDown(e, e.currentTarget.form)}
                />
                <button
                  type="button"
                  className="btn-tinted"
                  style={{ flex: '0 0 auto', whiteSpace: 'nowrap' }}
                  disabled={countdown > 0}
                  onClick={handleSendSms}
                >
                  {countdown > 0 ? `${countdown}s` : '获取验证码'}
                </button>
              </div>
            </div>

            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 12, color: 'var(--label-secondary)', cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={agreed}
                onChange={(e) => setAgreed(e.target.checked)}
                style={{ accentColor: 'var(--apple-blue)', width: 16, height: 16 }}
              />
              <span>我已阅读并同意菁师帮官方用户协议与隐私政策</span>
            </label>

            <button type="submit" className="btn-primary" disabled={submitting}>
              {submitting ? <Loader2 size={15} className="spin" aria-hidden="true" /> : null}
              登录并持久化保存
            </button>
          </form>
        )}

        {tab === 'token' && (
          <form onSubmit={handleTokenSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ fontSize: 12.5, color: 'var(--label-secondary)', lineHeight: 1.55 }}>
              如果你已在官网登录本人账号，可从浏览器 <code>localStorage.token</code> 复制令牌粘贴于此，本地将实时向官方 <code>/api/user</code> 校验并持久化。
            </div>
            <div>
              <label htmlFor="jwt-input" style={{ display: 'block', fontSize: 12.5, fontWeight: 600, marginBottom: 5 }}>
                会话令牌 (JWT)
              </label>
              <textarea
                id="jwt-input"
                className="text-input"
                rows={4}
                placeholder="eyJhbGciOi..."
                value={rawToken}
                onChange={(e) => setRawToken(e.target.value)}
                style={{ resize: 'vertical', fontFamily: 'ui-monospace, Consolas, monospace', fontSize: 12 }}
              />
            </div>
            <button type="submit" className="btn-primary" disabled={submitting}>
              {submitting ? <Loader2 size={15} className="spin" aria-hidden="true" /> : null}
              验证并保存账号
            </button>
          </form>
        )}

        <div
          style={{
            fontSize: 11.5,
            color: 'var(--label-tertiary)',
            paddingTop: 6,
            borderTop: '1px solid var(--separator)',
            lineHeight: 1.5,
          }}
        >
          凭证与会话仅保存在本机应用私有目录，不经过任何第三方服务器；开启自动续登后，临近过期或遇服务端失效会自动静默重新登录。
        </div>
      </div>
    </dialog>
  );
}
