import { CheckCircle2, Info, XCircle } from 'lucide-react';

export interface ToastItem {
  id: number;
  kind: 'info' | 'success' | 'error';
  text: string;
}

interface ToastHostProps {
  toasts: ToastItem[];
}

export function ToastHost({ toasts }: ToastHostProps) {
  if (toasts.length === 0) return null;
  return (
    <div className="toast-stack" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast-pill ${t.kind}`}>
          {t.kind === 'success' ? (
            <CheckCircle2 size={15} aria-hidden="true" />
          ) : t.kind === 'error' ? (
            <XCircle size={15} aria-hidden="true" />
          ) : (
            <Info size={15} aria-hidden="true" />
          )}
          <span>{t.text}</span>
        </div>
      ))}
    </div>
  );
}
