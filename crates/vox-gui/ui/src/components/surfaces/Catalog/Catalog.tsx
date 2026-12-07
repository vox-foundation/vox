import React from 'react';
import { MasterDetailWorkbench } from '../../ui/BentoGrid';
import { CommandCatalogForm } from '../../CommandCatalogForm';
import { useLabel } from '../../../hooks/useLanguage';
import { RomanSurfaceHeader } from '../../ui/RomanSurfaceHeader';
import { CommandWorkspaceNav } from '../../layout/CommandWorkspaceNav';
import { Icon } from '../../ui/Icons';
import type { CommandCatalogEntry } from '../../../types/catalog';

interface CatalogProps {
  catalog?: CommandCatalogEntry[];
  /** Palette handoff: select this CLI path (nonce re-applies a repeat of the same path). */
  prefill?: { path: string[]; nonce: number } | null;
}

export function Catalog({ catalog: entries = [], prefill }: CatalogProps) {
  const [catalogFilter, setCatalogFilter] = React.useState<'all' | 'gated' | 'compiled'>('all');

  const gatedCount = entries.filter((e) => Boolean(e.feature_gate)).length;
  const compiledCount = entries.filter((e) => e.compiled_in).length;
  const filteredEntries =
    catalogFilter === 'gated'
      ? entries.filter((e) => Boolean(e.feature_gate))
      : catalogFilter === 'compiled'
        ? entries.filter((e) => e.compiled_in)
        : entries;

  const catalog = {
    generated_from: 'tauri:get_command_catalog',
    entries: filteredEntries,
  };

  const catalogGauges = [
    {
      label: 'Commands',
      valueText: `${entries.length} Total`,
      ratio: entries.length > 0 ? filteredEntries.length / entries.length : 0,
      tone: 'gold' as const,
      purpose: 'Compiled clap CLI subcommands in registry',
      actionHint: 'Click to show all registered CLI subcommands',
      active: catalogFilter === 'all' && entries.length > 0,
      onClick: () => setCatalogFilter('all'),
    },
    {
      label: 'Optional',
      valueText: `${gatedCount} Gated`,
      ratio: entries.length > 0 ? gatedCount / entries.length : 0,
      tone: 'gold' as const,
      purpose: 'Optional or feature-gated CLI commands',
      actionHint:
        catalogFilter === 'gated'
          ? 'Click to clear feature-gate filter'
          : 'Click to filter catalog to feature-gated CLI commands',
      active: catalogFilter === 'gated',
      onClick: () => setCatalogFilter((f) => (f === 'gated' ? 'all' : 'gated')),
    },
    {
      label: 'Execution',
      valueText: entries.length > 0 ? `${compiledCount}/${entries.length} Ready` : 'Ready',
      ratio: entries.length > 0 ? compiledCount / entries.length : 0,
      tone: 'emerald' as const,
      purpose: 'Command execution status with built-in confirmation gates',
      actionHint:
        catalogFilter === 'compiled'
          ? 'Click to show all catalog commands'
          : 'Click to filter to ready-to-run commands',
      active: catalogFilter === 'compiled',
      onClick: () => setCatalogFilter((f) => (f === 'compiled' ? 'all' : 'compiled')),
    },
  ];

  const catCenterLabel = useLabel('cat-center');

  return (
    <div className="flex min-h-0 w-full min-w-0 flex-1 flex-col gap-3 p-4">
      <RomanSurfaceHeader
        domainTag="COMMANDS · COMMAND STUDIO"
        title="Command Studio"
        subtitle="Run any Vox command with guided forms, 1-click task recipes, and built-in confirmation gates."
        waxSealBadge="READY"
        icon={<Icon.catalog className="size-5 text-[#F3E5AB]" />}
        gauges={catalogGauges}
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <span className="sr-only">{catCenterLabel}</span>
            <CommandWorkspaceNav activeView="catalog" />
          </div>
        }
      />

      <CommandCatalogForm
        catalog={catalog}
        initialPath={prefill?.path}
        nonce={prefill?.nonce}
        renderWorkbench={({ master, detail, hasActiveDetail }) => (
          <MasterDetailWorkbench
            storageKey="vox.layout.catalog.v4"
            detailTitle="Command Specification"
            detailDescription="Guided command arguments, live CLI preview, and gated execution runner."
            hasActiveDetail={hasActiveDetail}
            defaultMasterPct={36}
            minMasterPct={28}
            minDetailPct={38}
            className="flex-1 min-h-[calc(100dvh-7.5rem)]"
            master={master}
            detail={detail}
          />
        )}
      />
    </div>
  );
}
