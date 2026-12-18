import { useState } from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { X } from 'lucide-react';
import { listen } from '@tauri-apps/api/event';
import { relaunch } from '@tauri-apps/plugin-process';
import { updatesApi } from './api';

interface ProgressPayload {
  downloaded: number;
  total?: number;
}

type InstallState =
  | { phase: 'idle' | 'restarting' }
  | { phase: 'installing'; progress: number }
  | { phase: 'error'; error: string }
  | { phase: 'done'; error?: string };

interface Props {
  open: boolean;
  currentVersion: string;
  updateVersion: string;
  notes: string | null;
  onClose: () => void;
}

export function UpdateSheet({ open, currentVersion, updateVersion, notes, onClose }: Props) {
  const [state, setState] = useState<InstallState>({ phase: 'idle' });
  const { phase } = state;
  const busy = phase === 'installing' || phase === 'restarting';
  const progress = state.phase === 'installing' ? state.progress : 100;
  const error = 'error' in state ? state.error : null;

  async function handleInstall() {
    if (busy || phase === 'done') return;
    setState({ phase: 'installing', progress: 0 });
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listen<ProgressPayload>('update:progress', ({ payload }) => {
        if (!payload.total) return;
        const percent = Math.min(100, Math.round((payload.downloaded / payload.total) * 100));
        setState((current) => current.phase === 'installing'
          ? { ...current, progress: Math.max(current.progress, percent) }
          : current);
      });
      await updatesApi.installUpdate();
      setState({ phase: 'done' });
    } catch (e) {
      setState({ phase: 'error', error: String(e) });
    } finally {
      unlisten?.();
    }
  }

  async function handleRelaunch() {
    if (phase !== 'done') return;
    setState({ phase: 'restarting' });
    try {
      await relaunch();
    } catch (e) {
      setState({ phase: 'done', error: `Failed to restart: ${String(e)}` });
    }
  }

  return (
    <Dialog.Root
      open={open}
      onOpenChange={(v) => !v && !busy && onClose()}
    >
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
              Update Available
            </Dialog.Title>
            <Dialog.Close asChild>
              <button
                type="button"
                className="p-1 rounded text-secondary hover:text-label hover:bg-control transition-colors disabled:opacity-40"
                title="Close"
                disabled={busy}
              >
                <X size={14} />
              </button>
            </Dialog.Close>
          </div>

          <div className="flex flex-col gap-4 p-5 flex-1">
            <div className="flex items-center gap-2 text-sm font-medium text-label">
              <span className="text-secondary">{currentVersion}</span>
              <span className="text-tertiary">→</span>
              <span>{updateVersion}</span>
            </div>

            {notes && (
              <div className="flex flex-col gap-1.5">
                <p className="text-xs text-secondary font-medium">Release notes</p>
                <p className="text-xs text-label leading-relaxed whitespace-pre-line line-clamp-6">
                  {notes.slice(0, 500)}
                </p>
              </div>
            )}

            {(phase === 'installing' || phase === 'done') && (
              <div className="flex flex-col gap-1.5">
                <div className="w-full h-1.5 rounded-full bg-control overflow-hidden">
                  <div
                    className="h-full bg-accent transition-all duration-300 rounded-full"
                    style={{ width: `${progress}%` }}
                  />
                </div>
                <p className="text-xs text-tertiary">{progress}%</p>
              </div>
            )}

            {error && <p role="alert" className="text-xs text-destructive">{error}</p>}

            <div className="flex gap-2 mt-auto">
              {phase === 'done' || phase === 'restarting' ? (
                <button
                  type="button"
                  onClick={() => void handleRelaunch()}
                  disabled={phase === 'restarting'}
                  className="flex-1 px-4 py-2 rounded text-sm font-medium bg-accent text-inverse
                    disabled:opacity-40 hover:bg-accent-hover active:opacity-80 transition-colors"
                >
                  {phase === 'restarting' ? 'Restarting…' : 'Restart to Apply'}
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => void handleInstall()}
                  disabled={phase === 'installing'}
                  className="flex-1 px-4 py-2 rounded text-sm font-medium bg-accent text-inverse
                    disabled:opacity-40 hover:bg-accent-hover active:opacity-80 transition-colors"
                >
                  {phase === 'installing' ? 'Installing…' : 'Download & Install'}
                </button>
              )}
              {phase !== 'done' && phase !== 'restarting' && (
                <button
                  type="button"
                  onClick={onClose}
                  disabled={phase === 'installing'}
                  className="px-4 py-2 rounded text-sm font-medium text-secondary
                    hover:text-label hover:bg-control disabled:opacity-40 transition-colors"
                >
                  Later
                </button>
              )}
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
