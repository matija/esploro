import { useEffect, useRef, useState } from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { X } from 'lucide-react';
import { useQueryClient } from '@tanstack/react-query';
import { licenseApi, LICENSE_STATUS_KEY } from './api';

type Activation =
  | { phase: 'idle' | 'activated' }
  | { phase: 'pending'; request: Promise<unknown> }
  | { phase: 'failed'; error: string };

interface Props {
  open: boolean;
  onClose: () => void;
}

export function LicenseActivationSheet({ open, onClose }: Props) {
  const queryClient = useQueryClient();
  const [key, setKey] = useState('');
  const [activation, setActivation] = useState<Activation>({ phase: 'idle' });
  const loading = activation.phase === 'pending';
  const activated = activation.phase === 'activated';
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  function handleClose() {
    setKey('');
    setActivation({ phase: 'idle' });
    closeRef.current();
  }

  useEffect(() => {
    if (!open || !activated) return;
    const timer = setTimeout(handleClose, 1200);
    return () => clearTimeout(timer);
  }, [open, activated]);

  async function handleActivate() {
    if (!key.trim() || loading || activated) return;
    const request = licenseApi.activate(key.trim());
    setActivation({ phase: 'pending', request });
    try {
      const status = await request;
      queryClient.setQueryData(LICENSE_STATUS_KEY, status);
      setActivation((current) => current.phase === 'pending' && current.request === request
        ? { phase: 'activated' } : current);
    } catch (e) {
      setActivation((current) => current.phase === 'pending' && current.request === request
        ? { phase: 'failed', error: String(e) } : current);
    }
  }

  return (
    <Dialog.Root open={open} onOpenChange={(v) => !v && handleClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 bg-black/40 z-50" />
        <Dialog.Content
          className="fixed right-0 top-0 h-full w-80 z-50 flex flex-col
            bg-content border-l border-separator shadow-2xl"
          aria-describedby={undefined}
          onOpenAutoFocus={(e) => e.preventDefault()}
        >
          <div className="flex items-center justify-between px-5 pt-5 pb-4 border-b border-separator">
            <Dialog.Title className="text-sm font-semibold text-label">
              Activate License
            </Dialog.Title>
            <Dialog.Close asChild>
              <button
                type="button"
                className="p-1 rounded text-secondary hover:text-label hover:bg-control transition-colors"
                title="Close"
              >
                <X size={14} />
              </button>
            </Dialog.Close>
          </div>

          <div className="flex flex-col gap-4 p-5 flex-1">
            <div className="flex flex-col gap-1.5">
              <label htmlFor="license-key-input" className="text-xs text-secondary">License Key</label>
              <textarea
                id="license-key-input"
                disabled={loading || activated}
                value={key}
                onChange={(e) => setKey(e.target.value)}
                onKeyDown={(e) => {
                  if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
                    e.preventDefault();
                    handleActivate();
                  }
                }}
                placeholder="Paste your license key from the email…"
                className="w-full h-20 px-3 py-2 text-xs font-mono rounded
                  bg-control border border-separator text-label
                  placeholder:text-secondary resize-none
                  focus:outline-none focus:ring-1 focus:ring-accent"
              />
            </div>

            {activation.phase === 'failed' && <p role="alert" className="text-xs text-destructive">{activation.error}</p>}
            {activated && (
              <p className="text-xs text-success">
                License activated successfully!
              </p>
            )}

            <button
              type="button"
              onClick={handleActivate}
              disabled={!key.trim() || loading || activated}
              className="px-4 py-2 rounded text-sm font-medium bg-accent text-inverse
                disabled:opacity-40 hover:bg-accent-hover active:opacity-80 transition-colors"
            >
              {loading ? 'Activating…' : 'Activate'}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
