import React from 'react';

const WORKSPACE_ITEMS: ReadonlyArray<{ view: 'catalog' | 'skills' | 'explorer'; label: string }> = [
  { view: 'catalog', label: 'Command Studio' },
  { view: 'skills', label: 'Skills & Plugins' },
  { view: 'explorer', label: 'Capability Matrix' },
];

/** Shared segmented navigation strip linking the Command Studio, Skills & Plugins, and Capability Matrix surfaces. */
export function CommandWorkspaceNav({ activeView }: { activeView: 'catalog' | 'skills' | 'explorer' }) {
  return (
    <nav className="vox-segmented-brass-bar shrink-0" aria-label="Command workspace views">
      {WORKSPACE_ITEMS.map(({ view, label }) => {
        const active = activeView === view;
        return (
          <button
            key={view}
            type="button"
            data-active={active ? 'true' : 'false'}
            aria-current={active ? 'page' : undefined}
            onClick={() =>
              window.dispatchEvent(new CustomEvent('vox:navigate-view', { detail: { view } }))
            }
            className={`inline-flex h-8 items-center px-3 font-display text-[11px] tracking-wider uppercase${active ? ' font-semibold' : ''}`}
          >
            {label}
          </button>
        );
      })}
    </nav>
  );
}
