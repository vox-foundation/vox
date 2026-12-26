import React, { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { Check, LogOut, Settings, UserPlus } from 'lucide-react';
import type { Toast } from '../../types/tauri';
import { formatProviderLabel, useAccounts } from '../../hooks/useAccounts';
import { sanitizeErrorForToast } from '../../lib/backendGuard';

interface SidebarAccountMenuProps {
  collapsed: boolean;
  appVersion?: string;
  orchDotClass: string;
  onOpenSettingsAccounts: () => void;
  pushToast: (t: Toast) => void;
}

function initialsFor(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return 'V';
  if (parts.length === 1) return parts[0].slice(0, 1).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

export function SidebarAccountMenu({
  collapsed,
  appVersion,
  orchDotClass,
  onOpenSettingsAccounts,
  pushToast,
}: SidebarAccountMenuProps) {
  const { activeAccount, accounts, switchAccount, signOutAccount } = useAccounts();
  const [open, setOpen] = useState(false);
  const [menuPos, setMenuPos] = useState<{ bottom: number; left: number } | null>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);

  const getEnabledMenuItems = (): HTMLElement[] => {
    if (!menuRef.current) return [];
    return Array.from(
      menuRef.current.querySelectorAll<HTMLElement>(
        '[role="menuitem"]:not([disabled]), [role="menuitemradio"]:not([disabled])',
      ),
    ).filter((el) => el.getAttribute('aria-disabled') !== 'true');
  };

  useEffect(() => {
    if (!open) return;
    const rafId = requestAnimationFrame(() => {
      const items = getEnabledMenuItems();
      const firstMenuItem = items.find((el) => el.getAttribute('role') === 'menuitem') ?? items[0];
      firstMenuItem?.focus();
    });
    const onOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (menuRef.current?.contains(target)) return;
      if (triggerRef.current?.contains(target)) return;
      setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    document.addEventListener('mousedown', onOutside);
    document.addEventListener('keydown', onKey);
    return () => {
      cancelAnimationFrame(rafId);
      document.removeEventListener('mousedown', onOutside);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  const handleMenuKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      setOpen(false);
      triggerRef.current?.focus();
      return;
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp' && e.key !== 'Home' && e.key !== 'End') {
      return;
    }
    const items = getEnabledMenuItems();
    if (items.length === 0) return;
    e.preventDefault();
    const activeEl = document.activeElement as HTMLElement | null;
    const currentIndex = activeEl ? items.indexOf(activeEl) : -1;
    if (e.key === 'Home') {
      items[0]?.focus();
    } else if (e.key === 'End') {
      items[items.length - 1]?.focus();
    } else if (e.key === 'ArrowDown') {
      const nextIndex = currentIndex >= 0 ? (currentIndex + 1) % items.length : 0;
      items[nextIndex]?.focus();
    } else if (e.key === 'ArrowUp') {
      const nextIndex = currentIndex >= 0 ? (currentIndex - 1 + items.length) % items.length : items.length - 1;
      items[nextIndex]?.focus();
    }
  };

  const toggleOpen = () => {
    if (open) {
      setOpen(false);
      return;
    }
    const rect = triggerRef.current?.getBoundingClientRect();
    if (rect && typeof window !== 'undefined') {
      const menuWidth = 240;
      const maxLeft = Math.max(8, window.innerWidth - menuWidth - 8);
      setMenuPos({
        bottom: Math.max(8, window.innerHeight - rect.bottom),
        left: Math.min(Math.max(8, rect.right + 8), maxLeft),
      });
    }
    setOpen(true);
  };

  const handleSwitch = async (targetId: string, label: string) => {
    setOpen(false);
    try {
      await switchAccount(targetId);
      pushToast({ tone: 'ok', title: 'Switched account', body: label, cause: 'backend-ok' });
    } catch (e) {
      pushToast({
        tone: 'warn',
        title: 'Switch account failed',
        body: sanitizeErrorForToast(e),
        cause: 'backend-error',
      });
    }
  };

  const handleSignOut = async () => {
    setOpen(false);
    try {
      await signOutAccount({ accountId: activeAccount.id });
      pushToast({
        tone: 'ok',
        title: 'Signed out',
        body: activeAccount.display_name,
        cause: 'backend-ok',
      });
    } catch (e) {
      pushToast({
        tone: 'warn',
        title: 'Sign out failed',
        body: sanitizeErrorForToast(e),
        cause: 'backend-error',
      });
    }
  };

  const providerLabel = formatProviderLabel(activeAccount.provider);
  const needsReauth =
    activeAccount.session_status === 'needs_reauth' ||
    activeAccount.session_status === 'revoked' ||
    activeAccount.session_status === 'expired';
  const rawAvatar = activeAccount.avatar_url?.trim() ?? '';
  const safeAvatarUrl =
    rawAvatar.startsWith('https://') || rawAvatar.startsWith('http://') ? rawAvatar : null;
  const versionShort = (appVersion ?? '0.6.0').split('+')[0].split(' ')[0];

  return (
    <div data-testid="sidebar-account-row" className="relative shrink-0">
      <button
        ref={triggerRef}
        type="button"
        data-testid="sidebar-account-trigger"
        onClick={toggleOpen}
        aria-haspopup="menu"
        aria-expanded={open}
        title={collapsed ? `${activeAccount.display_name} (${providerLabel})` : undefined}
        className={`vox-sidebar-identity flex w-full items-center ${
          collapsed ? 'justify-center px-1' : 'gap-2 px-2'
        } rounded-lg border border-(--color-nav-border) bg-(--color-nav-hover) py-1.5 text-left transition-colors hover:border-(--color-nav-border-strong) hover:bg-(--color-nav-active) cursor-pointer`}
      >
        <span className="sr-only">
          {collapsed ? `Account: ${activeAccount.display_name} (${providerLabel})` : 'Account: '}
        </span>
        <div aria-hidden="true" className="relative size-6 shrink-0 rounded-full border border-(--color-nav-border-strong) bg-(--color-nav-active) grid place-items-center text-(--color-nav-accent) font-display text-[10px] font-bold">
          {safeAvatarUrl ? (
            <img
              src={safeAvatarUrl}
              alt=""
              referrerPolicy="no-referrer"
              className="size-full rounded-full object-cover"
            />
          ) : (
            initialsFor(activeAccount.display_name)
          )}
          <span
            data-testid="sidebar-orch-freshness-dot"
            aria-hidden="true"
            className={`absolute -bottom-0.5 -right-0.5 size-2.5 rounded-full ring-2 ring-(--color-nav-bg) ${orchDotClass}`}
          />
        </div>
        {!collapsed && (
          <div className="flex-1 leading-tight overflow-hidden" data-allow-ellipsis="true">
            <div className="flex items-center gap-1.5 min-w-0">
              <span className="font-sans text-[11px] font-semibold normal-case tracking-normal text-(--color-nav-text) truncate">
                {activeAccount.display_name}
              </span>
              <span className="shrink-0 rounded-full border border-(--color-nav-border-strong) bg-(--color-nav-active) px-1.5 py-0 text-[8px] font-mono uppercase tracking-wider text-(--color-nav-text-dim)">
                {providerLabel}
              </span>
              {needsReauth && (
                <span
                  data-testid="sidebar-account-reauth-badge"
                  title="Session expired — sign in again in Account settings"
                  className="shrink-0 rounded-full border border-(--color-nav-accent) bg-(--color-nav-active) px-1.5 py-0 text-[8px] font-mono uppercase text-(--color-nav-accent)"
                >
                  Re-auth
                </span>
              )}
            </div>
            <div className="font-mono text-[9px] font-medium normal-case tracking-normal text-(--color-nav-text-dim) truncate">
              Vox Axis · v{versionShort}
            </div>
          </div>
        )}
      </button>

      {open &&
        typeof document !== 'undefined' &&
        createPortal(
          <div
            ref={menuRef}
            role="menu"
            aria-label="Account menu"
            data-testid="sidebar-account-menu"
            onKeyDown={handleMenuKeyDown}
            style={
              menuPos
                ? { bottom: `${menuPos.bottom}px`, left: `${menuPos.left}px` }
                : { bottom: '12px', left: '64px' }
            }
            className="vox-sidebar-flyout fixed z-[99999] w-64 rounded-xl border border-(--color-nav-border-strong) bg-(--color-nav-bg) p-2 text-(--color-nav-text) shadow-2xl ring-1 ring-(--color-nav-border-strong)/40 pointer-events-auto"
          >
            <div className="flex items-center justify-between px-2 py-1 text-[9px] font-display font-bold uppercase tracking-widest text-(--color-nav-text-dim) border-b border-(--color-nav-border) mb-1.5">
              <span>Accounts</span>
              <span className="font-mono text-[9px]">{accounts.length}</span>
            </div>
            <div className="flex flex-col gap-1 max-h-52 overflow-y-auto">
              {accounts.map(acc => {
                const isCurrent = acc.active || acc.id === activeAccount.id;
                return (
                  <button
                    key={acc.id}
                    type="button"
                    role="menuitemradio"
                    aria-checked={isCurrent}
                    data-testid={`sidebar-account-item-${acc.id}`}
                    onClick={() => {
                      if (!isCurrent) void handleSwitch(acc.id, acc.display_name);
                      else setOpen(false);
                    }}
                    className={`flex w-full items-center justify-between gap-2 rounded-lg border px-2 py-1.5 text-left text-xs transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-(--color-nav-accent) ${
                      isCurrent
                        ? 'border-(--color-nav-accent)/45 bg-(--color-nav-active) text-(--color-nav-text) font-semibold'
                        : 'border-transparent text-(--color-nav-text-dim) hover:border-(--color-nav-border) hover:bg-(--color-nav-hover) hover:text-(--color-nav-text)'
                    }`}
                  >
                    <span className="size-6 shrink-0 rounded-full border border-(--color-nav-border-strong) bg-(--color-nav-hover) grid place-items-center text-[10px] font-bold text-(--color-nav-accent)">
                      {initialsFor(acc.display_name)}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="truncate normal-case">{acc.display_name}</div>
                      <div className="truncate font-mono text-[10px] normal-case text-(--color-nav-text-dim)">
                        {formatProviderLabel(acc.provider)}
                        {acc.handle ? ` · @${acc.handle}` : ''}
                      </div>
                    </div>
                    {isCurrent && (
                      <Check className="size-3.5 shrink-0 text-(--color-nav-accent)" aria-hidden="true" />
                    )}
                  </button>
                );
              })}
            </div>
            <div className="my-1 border-t border-(--color-nav-border)" />
            <button
              type="button"
              role="menuitem"
              data-testid="sidebar-account-add"
              onClick={() => {
                setOpen(false);
                onOpenSettingsAccounts();
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-xs text-(--color-nav-text-dim) hover:bg-(--color-nav-hover) hover:text-(--color-nav-text)"
            >
              <UserPlus className="size-3.5 shrink-0" aria-hidden="true" />
              <span>Add account…</span>
            </button>
            <button
              type="button"
              role="menuitem"
              data-testid="sidebar-account-settings"
              onClick={() => {
                setOpen(false);
                onOpenSettingsAccounts();
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-xs text-(--color-nav-text-dim) hover:bg-(--color-nav-hover) hover:text-(--color-nav-text)"
            >
              <Settings className="size-3.5 shrink-0" aria-hidden="true" />
              <span>Account settings</span>
            </button>
            <button
              type="button"
              role="menuitem"
              data-testid="sidebar-account-signout"
              onClick={() => void handleSignOut()}
              className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-xs text-(--color-nav-text-dim) hover:bg-(--color-nav-hover) hover:text-(--color-nav-text)"
            >
              <LogOut className="size-3.5 shrink-0" aria-hidden="true" />
              <span>Sign out</span>
            </button>
          </div>,
          document.body,
        )}
    </div>
  );
}
