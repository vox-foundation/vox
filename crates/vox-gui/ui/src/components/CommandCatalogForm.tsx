import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { CommandCatalog, CommandCatalogEntry, CommandCatalogArgument } from '../types/catalog';
import { voxTransport } from '../transport';
import { sanitizeErrorForToast } from '../lib/backendGuard';
import { confirmationRequiredId } from '../lib/capabilityRun';
import { ConfirmRunDialog } from './layout/ConfirmRunDialog';
import { BentoCard, BentoGrid, BentoScrollRegion } from './ui/BentoGrid';
import { RomanMedallion } from './ui/RomanTooltip';
import { Icon } from './ui/Icons';
import { VoxSelect } from './ui/Select';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from './ui/Collapsible';
import { CommandCatalogVuvDeck } from '../generated/vuv/CommandCatalogVuvDeck';
import { vuvText } from '../lib/i18n/vuvLabels';

export interface ExecuteOutput {
    exit_code: number;
    stdout: string;
    stderr: string;
}

/** Which input control a typed argument should render as. */
export type ArgControl = 'flag' | 'select' | 'count' | 'text';

/**
 * Map a clap-derived argument (SP-1 typed metadata) to its GUI control:
 * boolean flags -> checkbox, repeatable counters -> number, enumerated values
 * -> dropdown, everything else -> free text.
 */
export function argControl(arg: CommandCatalogArgument): ArgControl {
    if (arg.value_kind === 'count') return 'count';
    if (arg.value_kind === 'flag' || !arg.takes_value) return 'flag';
    if (arg.possible_values && arg.possible_values.length > 0) return 'select';
    return 'text';
}

export interface CommandCatalogWorkbenchSlots {
    master: React.ReactNode;
    detail: React.ReactNode;
    hasActiveDetail: boolean;
}

type DomainCategory = 'all' | 'core' | 'ci-audit' | 'mens' | 'workspace';

type RecipeGroup = 'core' | 'quality' | 'deploy';

interface WorkflowRecipe {
    id: string;
    group: RecipeGroup;
    label: string;
    hint: string;
    path: string[];
    fallbackPath?: string[];
    presetArgs?: Record<string, string | boolean>;
    rawArgs?: string;
}

const WORKFLOW_RECIPES: WorkflowRecipe[] = [
    { id: 'check-ws', group: 'core', label: 'Check Workspace', hint: 'Typecheck & lint a .vox script', path: ['check'], rawArgs: 'scripts/setup.vox' },
    { id: 'run-tests', group: 'core', label: 'Run Tests', hint: 'Run tests on a .vox file', path: ['test'], rawArgs: 'scripts/setup.vox' },
    { id: 'build-ws', group: 'core', label: 'Build Script', hint: 'Compile a .vox target', path: ['build'], rawArgs: 'scripts/setup.vox' },
    { id: 'fmt-code', group: 'core', label: 'Format Script', hint: 'Canonical .vox formatting', path: ['fmt'], rawArgs: 'scripts/setup.vox' },
    { id: 'code-audit', group: 'quality', label: 'Code Audit', hint: 'Policy & anti-stub scan', path: ['audit', 'code'], fallbackPath: ['audit'] },
    { id: 'pre-push', group: 'quality', label: 'Pre-Push Checks', hint: 'Full CI pre-push suite', path: ['ci', 'pre-push'], fallbackPath: ['ci', 'ssot-drift'] },
    { id: 'ssot-drift', group: 'quality', label: 'Contract Drift', hint: 'Verify docs & generated files', path: ['ci', 'ssot-drift'], fallbackPath: ['audit'] },
    { id: 'ws-doctor', group: 'quality', label: 'Workspace Doctor', hint: 'Check setup & toolchain health', path: ['doctor'], fallbackPath: ['audit', 'core'] },
    { id: 'secrets-doc', group: 'deploy', label: 'Secrets Health', hint: 'Verify configured API keys', path: ['secrets', 'doctor'], fallbackPath: ['doctor'] },
    { id: 'deploy-stat', group: 'deploy', label: 'Deploy Status', hint: 'Preview deployment target', path: ['deploy'], presetArgs: { 'dry-run': true }, fallbackPath: ['doctor'] },
    { id: 'container-bld', group: 'deploy', label: 'Container Build', hint: 'Build container image', path: ['container', 'build'], fallbackPath: ['deploy'] },
    { id: 'db-status', group: 'deploy', label: 'Database Status', hint: 'Inspect local database state', path: ['db', 'status'], fallbackPath: ['doctor'] },
];

function classifyCommandDomain(cmd: CommandCatalogEntry): Exclude<DomainCategory, 'all'> {
    const head = (cmd.path[0] ?? '').toLowerCase();
    const grp = (cmd.source_group ?? '').toLowerCase();
    if (head === 'ci' || head === 'audit' || grp === 'ci' || grp === 'audit') return 'ci-audit';
    if (head === 'mens' || head === 'research' || head === 'scientia' || grp === 'mens' || grp === 'ai') return 'mens';
    if (['lock', 'sync', 'py', 'db', 'deploy', 'secrets', 'skill', 'ars', 'ext'].includes(head)) return 'workspace';
    return 'core';
}

function isAliasMirror(cmd: CommandCatalogEntry): boolean {
    const head = (cmd.path[0] ?? '').toLowerCase();
    return head === 'ars' || head === 'ext';
}

function buildCliPreview(
    cmd: CommandCatalogEntry,
    argValues: Record<string, string | boolean>,
    argsInput: string,
): string {
    const parts = ['vox', ...cmd.path];
    for (const arg of cmd.arguments ?? []) {
        const fieldKey = arg.long || arg.name;
        const val = argValues[fieldKey];
        const flag = arg.long ? `--${arg.long}` : arg.short ? `-${arg.short}` : null;
        if (!flag) {
            if (typeof val === 'string' && val.trim()) parts.push(val.trim());
        } else if (typeof val === 'boolean') {
            if (val) parts.push(flag);
        } else if (typeof val === 'string' && val.trim()) {
            parts.push(flag, val.trim());
        }
    }
    const extra = argsInput.trim();
    if (extra) parts.push(extra);
    return parts.join(' ');
}

export function CommandCatalogForm({
    catalog,
    initialPath,
    nonce,
    renderWorkbench,
}: {
    catalog: CommandCatalog;
    /** Palette handoff: command path to select; re-applied whenever `nonce` changes. */
    initialPath?: string[];
    nonce?: number;
    /** Optional MasterDetailWorkbench layout wrapper supplied by Catalog surface. */
    renderWorkbench?: (slots: CommandCatalogWorkbenchSlots) => React.ReactNode;
}) {
    const [selectedPath, setSelectedPath] = useState<string | null>(null);
    const [filterQuery, setFilterQuery] = useState('');
    const [domainFilter, setDomainFilter] = useState<DomainCategory>('all');
    const [recipeGroup, setRecipeGroup] = useState<RecipeGroup>('core');
    const [hideAliasMirrors, setHideAliasMirrors] = useState(true);
    const [advancedOpen, setAdvancedOpen] = useState(false);
    const [recentPaths, setRecentPaths] = useState<string[]>([]);
    const [copiedCli, setCopiedCli] = useState(false);
    const [argsInput, setArgsInput] = useState('');
    const [argValues, setArgValues] = useState<Record<string, string | boolean>>({});
    const [pendingConfirm, setPendingConfirm] = useState<{ id: string; path: string[]; args: Record<string, unknown> } | null>(null);
    const runToken = useRef(0);
    const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
    const pendingScrollPathRef = useRef<string | null>(null);
    const [running, setRunning] = useState(false);
    const [output, setOutput] = useState<{ success?: boolean; data?: ExecuteOutput; error?: string } | null>(null);

    const commandList = catalog?.entries || [];
    const aliasMirrorCount = useMemo(
        () => commandList.filter((cmd) => isAliasMirror(cmd)).length,
        [commandList],
    );

    const visibleCommands = useMemo(() => {
        const q = filterQuery.trim().toLowerCase();
        return commandList.filter((cmd) => {
            if (hideAliasMirrors && isAliasMirror(cmd)) return false;
            if (domainFilter !== 'all' && classifyCommandDomain(cmd) !== domainFilter) return false;
            if (!q) return true;
            const p = cmd.path.join(' ').toLowerCase();
            return (
                p.includes(q) ||
                cmd.about.toLowerCase().includes(q) ||
                cmd.source_group.toLowerCase().includes(q) ||
                cmd.tier.toLowerCase().includes(q) ||
                cmd.aliases.some((a) => a.toLowerCase().includes(q))
            );
        });
    }, [commandList, filterQuery, domainFilter, hideAliasMirrors]);

    const handleCommandSelect = (
        pathArray: string[],
        overrideArgs?: Record<string, string | boolean>,
        rawArgs?: string,
    ) => {
        const path = pathArray.join(' ');
        setSelectedPath(path);
        setArgsInput(rawArgs ?? '');
        setAdvancedOpen(false);
        const cmd = commandList.find((c: CommandCatalogEntry) => c.path.join(' ') === path);
        const seeded: Record<string, string | boolean> = {};
        for (const arg of cmd?.arguments ?? []) {
            const def = arg.default_values?.[0];
            if (def === undefined) continue;
            const fieldKey = arg.long || arg.name;
            seeded[fieldKey] = argControl(arg) === 'flag' ? def === 'true' : def;
        }
        setArgValues(overrideArgs ? { ...seeded, ...overrideArgs } : seeded);
        setOutput(null);
        setPendingConfirm(null);
        runToken.current += 1;
        setRunning(false);
    };

    const applyRecipe = (recipe: WorkflowRecipe) => {
        const exact = commandList.find((c) => c.path.join(' ') === recipe.path.join(' '));
        const fallback = recipe.fallbackPath
            ? commandList.find((c) => c.path.join(' ') === recipe.fallbackPath!.join(' '))
            : undefined;
        const target = exact ?? fallback ?? commandList[0];
        if (!target) return;
        setDomainFilter('all');
        setFilterQuery('');
        handleCommandSelect(target.path, recipe.presetArgs, recipe.rawArgs);
    };

    useEffect(() => {
        return () => {
            if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
        };
    }, []);

    useEffect(() => {
        if (!initialPath || nonce === undefined) return;
        setFilterQuery('');
        setDomainFilter('all');
        setHideAliasMirrors(false);
        pendingScrollPathRef.current = initialPath.join(' ');
        handleCommandSelect(initialPath);
        // eslint-disable-next-line react-hooks/exhaustive-deps -- keyed on nonce on purpose
    }, [nonce]);

    useEffect(() => {
        if (selectedPath === null && visibleCommands.length > 0 && (!initialPath || nonce === undefined)) {
            handleCommandSelect(visibleCommands[0].path);
        }
        // eslint-disable-next-line react-hooks/exhaustive-deps -- auto-select first command when unset so detail pane and CLI preview are active immediately
    }, [selectedPath, visibleCommands.length]);

    useEffect(() => {
        const pending = pendingScrollPathRef.current;
        if (!pending) return;
        const el = document.querySelector(`[data-catalog-path="${CSS.escape(pending)}"]`);
        if (el) {
            pendingScrollPathRef.current = null;
            el.scrollIntoView?.({ block: 'center' });
        }
    }, [selectedPath, hideAliasMirrors, domainFilter, filterQuery]);

    const buildArgs = (cmd: CommandCatalogEntry): Record<string, unknown> => {
        const argsObj: Record<string, unknown> = {};
        const positionals: string[] = [];
        for (const arg of cmd.arguments ?? []) {
            const fieldKey = arg.long || arg.name;
            const val = argValues[fieldKey];
            if (!arg.long && !arg.short) {
                if (typeof val === 'string' && val) positionals.push(val);
            } else if (typeof val === 'boolean') {
                if (val) argsObj[fieldKey] = true;
            } else if (val) {
                argsObj[fieldKey] = val;
            }
        }
        if (positionals.length) argsObj.__positionals = positionals;
        argsObj.__argv = argsInput.trim().split(/\s+/).filter(Boolean);
        return argsObj;
    };

    const run = async (path: string[], args: Record<string, unknown>, confirmed?: boolean) => {
        if (running) return;
        const token = ++runToken.current;
        setRunning(true);
        const joined = path.join(' ');
        setRecentPaths((prev) => [joined, ...prev.filter((p) => p !== joined)].slice(0, 5));
        try {
            const res = await voxTransport.executeCommand(path, args, { confirmed });
            if (token === runToken.current) setOutput({ success: true, data: res });
        } catch (err) {
            if (token !== runToken.current) return;
            const id = confirmationRequiredId(err);
            if (id) {
                setPendingConfirm({ id, path, args });
                return;
            }
            setOutput({ error: sanitizeErrorForToast(err) });
        } finally {
            if (token === runToken.current) setRunning(false);
        }
    };

    const handleExecute = () => {
        const cmd = commandList.find((c: CommandCatalogEntry) => c.path.join(' ') === selectedPath);
        if (!cmd) return;
        const profile = (cmd as CommandCatalogEntry & { execution_profile?: string }).execution_profile;
        if (profile === 'interactive_tty') {
            setOutput({
                error: `vox ${cmd.path.join(' ')} requires an interactive TTY. Open it in Scriptorium Console (vox term) instead of Catalog.`,
            });
            return;
        }
        if (profile === 'long_lived_daemon') {
            setOutput({
                error: `vox ${cmd.path.join(' ')} is a long-lived daemon and cannot run through oneshot execute_command. Use its supervised panel or Scriptorium Console.`,
            });
            return;
        }
        if (profile === 'stdin_secret') {
            setOutput({
                error: `vox ${cmd.path.join(' ')} reads a secret from stdin and cannot run through Catalog. Use Settings -> Secrets or run \`vox secrets\` in Scriptorium Console.`,
            });
            return;
        }
        void run(cmd.path, buildArgs(cmd));
    };

    const currentCommand = commandList.find((c: CommandCatalogEntry) => c.path.join(' ') === selectedPath);
    const focusControlOnClick = (e: React.MouseEvent<HTMLElement>) => {
        const t = e.target;
        if ((t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement) && !t.disabled && document.activeElement !== t) {
            t.focus();
        }
    };

    const allArgs = currentCommand?.arguments ?? [];
    const primaryArgs = useMemo(() => {
        const required = allArgs.filter((a) => a.required);
        const optional = allArgs.filter((a) => !a.required).slice(0, 2);
        return [...required, ...optional];
    }, [allArgs]);
    const extraOptionalArgs = useMemo(() => {
        const primarySet = new Set(primaryArgs.map((a) => a.name));
        return allArgs.filter((a) => !primarySet.has(a.name));
    }, [allArgs, primaryArgs]);

    const renderArgField = (arg: CommandCatalogArgument) => {
        const control = argControl(arg);
        const label = arg.long ? `--${arg.long}` : (arg.short ? `-${arg.short}` : arg.name);
        const fieldKey = arg.long || arg.name;
        const inputClass =
            'h-8 w-full rounded-lg border border-border-strong bg-bg-surface px-3 py-1 font-sans text-xs text-text-primary focus:outline-hidden transition-colors';
        return (
            <div key={arg.name} className="vox-recessed-tablet flex min-w-0 flex-col rounded-[10px] p-3">
                <div className="mb-1 flex items-center gap-2">
                    {control === 'flag' && (
                        <input
                            type="checkbox"
                            id={arg.name}
                            checked={!!argValues[fieldKey]}
                            onChange={(e) => setArgValues((prev) => ({ ...prev, [fieldKey]: e.target.checked }))}
                            className="size-4 rounded-md border border-border-strong bg-bg-surface"
                        />
                    )}
                    <label htmlFor={arg.name} className="font-display text-xs font-semibold tracking-wide text-text-primary">
                        {label}
                    </label>
                    {arg.required && <span className="font-sans text-[11px] font-semibold text-status-error">REQUIRED</span>}
                </div>
                {arg.help && <div className="mb-1.5 font-sans text-[11px] text-text-muted">{arg.help}</div>}
                {control === 'select' && (
                    <VoxSelect
                        id={arg.name}
                        aria-label={label}
                        value={(argValues[fieldKey] as string) ?? ''}
                        onValueChange={(v) => setArgValues((prev) => ({ ...prev, [fieldKey]: v }))}
                        options={[
                            ...(!arg.required ? [{ value: '', label: 'Select option...' }] : []),
                            ...(arg.possible_values ?? []).map((v) => ({ value: v, label: v })),
                        ]}
                        className={inputClass}
                    />
                )}
                {control === 'count' && (
                    <input
                        type="number"
                        min={0}
                        id={arg.name}
                        value={(argValues[fieldKey] as string) ?? ''}
                        onChange={(e) => setArgValues((prev) => ({ ...prev, [fieldKey]: e.target.value }))}
                        placeholder={arg.name}
                        className={inputClass}
                    />
                )}
                {control === 'text' && (
                    <input
                        type="text"
                        id={arg.name}
                        value={(argValues[fieldKey] as string) ?? ''}
                        onChange={(e) => setArgValues((prev) => ({ ...prev, [fieldKey]: e.target.value }))}
                        placeholder={arg.name}
                        className={inputClass}
                    />
                )}
            </div>
        );
    };

    const masterPane = (
        <div onClick={focusControlOnClick} className="flex min-h-0 min-w-0 flex-1 flex-col gap-2.5 text-text-primary">
            <CommandCatalogVuvDeck
                show_header={!renderWorkbench}
                domain_tag={vuvText('vuv_command_catalog_domain_tag', 'COMMANDS · CATALOG FORM')}
                title={vuvText('vuv_command_catalog_title', 'Command Catalog')}
                subtitle={vuvText('vuv_command_catalog_subtitle', 'Filter compiled CLI subcommands, arguments, and live command previews.')}
                wax_seal={vuvText('vuv_command_catalog_wax_seal', 'TYPED CLI')}
                catalog_label={vuvText('vuv_command_catalog_catalog_label', 'Catalog')}
                catalog_purpose={vuvText('vuv_command_catalog_catalog_purpose', 'Filtered vs total clap subcommands')}
                catalog_hint={vuvText('vuv_command_catalog_catalog_hint', 'Reset domain filter to show all commands')}
                visible_value={`${visibleCommands.length}/${commandList.length}`}
                visible_ratio={commandList.length > 0 ? visibleCommands.length / commandList.length : 0}
                catalog_active={domainFilter === 'all' && filterQuery.trim().length === 0}
                aliases_label={vuvText('vuv_command_catalog_aliases_label', 'Aliases')}
                aliases_purpose={vuvText('vuv_command_catalog_aliases_purpose', 'Legacy Latin alias mirror visibility')}
                aliases_hint={vuvText('vuv_command_catalog_aliases_hint', 'Toggle legacy alias mirrors')}
                aliases_value={`${aliasMirrorCount} Mirrors`}
                aliases_active={!hideAliasMirrors}
                cli_aria_label={vuvText('vuv_command_catalog_cli_aria_label', 'Command Studio live CLI preview')}
                cli_preview={`$ ${currentCommand ? buildCliPreview(currentCommand, argValues, argsInput) : 'vox features --domain all'}`}
                on_clear_filter={() => {
                    setDomainFilter('all');
                    setFilterQuery('');
                }}
                on_toggle_aliases={() => setHideAliasMirrors((h) => !h)}
            />
            <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                    <RomanMedallion active size="sm">
                        <Icon.command className="size-3.5" />
                    </RomanMedallion>
                    <h3 className="vox-roman-accent font-display text-sm font-bold tracking-widest uppercase">Command Catalog</h3>
                </div>
                <span className="font-sans text-[11px] font-semibold text-text-muted">
                    {visibleCommands.length}/{commandList.length}
                </span>
            </div>

            <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Command domain filters">
                {(
                    [
                        ['all', 'All'],
                        ['core', 'Core'],
                        ['ci-audit', 'CI & Audit'],
                        ['mens', 'AI & Mens'],
                        ['workspace', 'Workspace'],
                    ] as const
                ).map(([id, label]) => (
                    <button
                        key={id}
                        type="button"
                        data-roman-plaque="true"
                        aria-pressed={domainFilter === id}
                        onClick={() => setDomainFilter(id)}
                        className="vox-brass-plaque-btn inline-flex h-8 items-center rounded-lg px-2.5 font-display text-[11px] tracking-wider uppercase"
                    >
                        {label}
                    </button>
                ))}
            </div>

            <div className="flex items-center gap-2">
                <input
                    type="search"
                    aria-label="Filter CLI commands"
                    value={filterQuery}
                    onChange={(e) => setFilterQuery(e.target.value)}
                    placeholder="Filter commands, groups, or aliases..."
                    className="h-8 flex-1 rounded-lg border border-border-strong bg-bg-surface px-3 py-1 font-sans text-xs text-text-primary placeholder:text-text-muted focus:outline-hidden transition-colors"
                />
                {aliasMirrorCount > 0 && (
                    <button
                        type="button"
                        data-roman-plaque="true"
                        aria-pressed={hideAliasMirrors}
                        onClick={() => setHideAliasMirrors((h) => !h)}
                        className="vox-brass-plaque-btn inline-flex h-8 shrink-0 items-center rounded-lg px-2.5 font-display text-[11px]"
                        title="Hide legacy alias mirrors (ars, ext)"
                    >
                        {hideAliasMirrors ? `Hide Aliases (${aliasMirrorCount})` : `Show Aliases (${aliasMirrorCount})`}
                    </button>
                )}
            </div>

            {recentPaths.length > 0 && (
                <div className="flex flex-wrap items-center gap-1.5">
                    <span className="font-display text-[11px] uppercase tracking-wider text-text-muted">Recent:</span>
                    {recentPaths.map((rp) => (
                        <button
                            key={rp}
                            type="button"
                            data-roman-plaque="true"
                            onClick={() => handleCommandSelect(rp.split(' '))}
                            className="vox-brass-plaque-btn inline-flex h-7 items-center rounded-lg px-2.5 font-display text-[11px]"
                        >
                            vox {rp}
                        </button>
                    ))}
                </div>
            )}

            <BentoScrollRegion ariaLabel="Compiled CLI command list" className="flex-1 pr-1">
                <ul className="list-none space-y-1 p-0">
                    {visibleCommands.map((cmd: CommandCatalogEntry) => {
                        const p = cmd.path.join(' ');
                        const isSelected = selectedPath === p;
                        return (
                            <li
                                key={p}
                                data-catalog-path={p}
                                aria-current={isSelected ? 'true' : undefined}
                                onClick={() => handleCommandSelect(cmd.path)}
                                className={`cursor-pointer rounded-[10px] border px-3 py-2 font-sans text-xs transition-colors ${
                                    isSelected
                                        ? 'vox-recessed-tablet border-border-strong font-semibold text-text-primary'
                                        : 'border-border-subtle bg-bg-surface/75 text-text-secondary hover:border-border-strong hover:bg-bg-elevated hover:text-text-primary'
                                }`}
                            >
                                <div className="flex items-center justify-between gap-2">
                                    <span className="truncate font-display text-sm font-semibold">vox {p}</span>
                                    {cmd.has_subcommands && <Icon.chevR className="size-3.5 shrink-0 text-text-muted" aria-hidden="true" />}
                                </div>
                                <div className="mt-1 flex flex-wrap items-center gap-1.5">
                                    <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-display text-[11px] uppercase tracking-wider">
                                        {cmd.tier}
                                    </span>
                                    {cmd.aliases.length > 0 && (
                                        <span className="text-[11px] text-text-muted">
                                            alias: {cmd.aliases.join(', ')}
                                        </span>
                                    )}
                                </div>
                            </li>
                        );
                    })}
                </ul>
            </BentoScrollRegion>
        </div>
    );

    const previewLine = currentCommand ? buildCliPreview(currentCommand, argValues, argsInput) : '';

    const detailPane = (
        <BentoScrollRegion onClick={focusControlOnClick} ariaLabel="Command specification and execution form" className="flex-1 pr-1 text-text-primary">
            {commandList.length > 0 && (
                <div className="vox-recessed-tablet mb-4 rounded-[12px] p-3">
                    <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
                        <span className="vox-roman-accent font-display text-xs font-bold tracking-wider uppercase">
                            Quick Task Recipes
                        </span>
                        <div className="vox-segmented-brass-bar" role="tablist" aria-label="Recipe categories">
                            {([
                                ['core', 'Core'],
                                ['quality', 'Quality'],
                                ['deploy', 'Deploy & Env'],
                            ] as const).map(([gid, glabel]) => (
                                <button
                                    key={gid}
                                    type="button"
                                    role="tab"
                                    aria-selected={recipeGroup === gid}
                                    onClick={() => setRecipeGroup(gid)}
                                    className="inline-flex h-7 items-center px-2.5 font-display text-[11px] tracking-wider uppercase"
                                >
                                    {glabel}
                                </button>
                            ))}
                        </div>
                    </div>
                    <div className="grid grid-cols-2 gap-2 @2xl/surface:grid-cols-4">
                        {WORKFLOW_RECIPES.filter((r) => r.group === recipeGroup).map((r) => (
                            <button
                                key={r.id}
                                type="button"
                                onClick={() => applyRecipe(r)}
                                className="vox-recessed-tablet flex h-auto min-h-9 flex-col items-start justify-center rounded-[10px] px-3 py-2 text-left transition-all hover:border-border-strong"
                            >
                                <span className="font-display text-xs font-semibold text-text-primary">{r.label}</span>
                                <span className="font-sans text-[11px] text-text-muted">{r.hint}</span>
                            </button>
                        ))}
                    </div>
                </div>
            )}

            {currentCommand ? (
                <div className="space-y-4">
                    <div>
                        <div className="mb-1.5 flex flex-wrap items-center justify-between gap-3">
                            <div className="flex items-center gap-3">
                                <RomanMedallion active size="md">
                                    <Icon.command className="size-4" />
                                </RomanMedallion>
                                <h2 className="vox-roman-accent font-display text-lg font-bold">vox {selectedPath}</h2>
                            </div>
                            <div className="flex flex-wrap items-center gap-1.5 font-display text-[11px]">
                                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 uppercase">
                                    {currentCommand.source_group}
                                </span>
                                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 text-status-ok">
                                    {currentCommand.compiled_in ? 'Ready' : 'Feature Gated'}
                                </span>
                                {currentCommand.feature_gate && (
                                    <span className="vox-roman-chip rounded-lg border px-2 py-0.5 text-status-warn">
                                        gate: {currentCommand.feature_gate}
                                    </span>
                                )}
                                <button
                                    type="button"
                                    data-roman-plaque="true"
                                    onClick={async () => {
                                        try {
                                            if (!navigator.clipboard?.writeText) return;
                                            await navigator.clipboard.writeText(previewLine);
                                            setCopiedCli(true);
                                            if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
                                            copyTimerRef.current = setTimeout(() => {
                                                setCopiedCli(false);
                                                copyTimerRef.current = null;
                                            }, 1500);
                                        } catch {
                                            setCopiedCli(false);
                                        }
                                    }}
                                    className="vox-brass-plaque-btn inline-flex h-7 items-center rounded-lg px-2.5 text-[11px]"
                                >
                                    {copiedCli ? 'Copied' : 'Copy CLI'}
                                </button>
                                <button
                                    type="button"
                                    data-roman-plaque="true"
                                    onClick={() =>
                                        window.dispatchEvent(
                                            new CustomEvent('vox:navigate-view', { detail: { view: 'console' } }),
                                        )
                                    }
                                    className="vox-brass-plaque-btn inline-flex h-7 items-center rounded-lg px-2.5 text-[11px]"
                                >
                                    Open Console
                                </button>
                            </div>
                        </div>
                        <p className="font-sans text-sm text-text-secondary">{currentCommand.about}</p>
                    </div>

                    <div
                        data-testid="catalog-cli-preview"
                        data-terminal-well="true"
                        data-terminal-mono="true"
                        className="vox-terminal-well p-3 text-xs"
                    >
                        <div className="mb-1.5 flex flex-wrap items-center justify-between gap-2 text-[11px] uppercase tracking-wider text-text-muted">
                            <span>Command Preview</span>
                            <span>{allArgs.length} parameters</span>
                        </div>
                        <code className="block break-all">
                            $ {previewLine}
                        </code>
                    </div>

                    {primaryArgs.length > 0 && (
                        <div className="space-y-3">
                            <h3 className="vox-roman-accent border-b border-border-subtle pb-1.5 font-display text-sm font-bold tracking-widest uppercase">
                                Arguments &amp; Flags
                            </h3>
                            <div className="grid grid-cols-1 gap-3 @2xl/surface:grid-cols-2">
                                {primaryArgs.map((arg) => renderArgField(arg))}
                            </div>
                        </div>
                    )}

                    {extraOptionalArgs.length > 0 && (
                        <Collapsible open={advancedOpen} onOpenChange={setAdvancedOpen} className="vox-recessed-tablet rounded-[10px] p-3">
                            <CollapsibleTrigger className="vox-brass-plaque-btn flex h-8 w-full items-center justify-between rounded-lg px-3 font-display text-xs font-semibold tracking-wider uppercase">
                                <span>Advanced Flags ({extraOptionalArgs.length})</span>
                                <span>{advancedOpen ? 'Hide' : 'Show'}</span>
                            </CollapsibleTrigger>
                            <CollapsibleContent className="mt-3 grid grid-cols-1 gap-3 @2xl/surface:grid-cols-2">
                                {extraOptionalArgs.map((arg) => renderArgField(arg))}
                            </CollapsibleContent>
                        </Collapsible>
                    )}

                    <div className="flex flex-col">
                        <label htmlFor="catalog-raw-args" className="mb-1 font-display text-xs font-bold tracking-widest text-text-secondary uppercase">
                            Additional Raw Arguments
                        </label>
                        <input
                            id="catalog-raw-args"
                            type="text"
                            placeholder="e.g. --json --force"
                            value={argsInput}
                            onChange={(e) => setArgsInput(e.target.value)}
                            className="h-9 w-full rounded-lg border border-border-strong bg-bg-surface px-3 py-1.5 font-sans text-sm text-text-primary focus:outline-hidden transition-colors"
                        />
                    </div>

                    <div className="flex items-center gap-2">
                        <button
                            type="button"
                            data-roman-plaque="true"
                            onClick={handleExecute}
                            disabled={running}
                            aria-busy={running}
                            className="vox-brass-plaque-btn inline-flex h-9 items-center rounded-lg px-5 font-display text-xs font-bold uppercase tracking-widest disabled:cursor-wait disabled:opacity-60"
                        >
                            {running ? 'Running...' : 'Run'}
                        </button>
                    </div>

                    {output && (
                        <div data-terminal-well="true" data-terminal-mono="true" className="vox-terminal-well p-4">
                            <h4 className="mb-2 font-display text-sm font-bold tracking-widest uppercase">Execution Result</h4>
                            {output.error ? (
                                <div className="text-sm text-status-error">Error: {output.error}</div>
                            ) : (
                                <>
                                    <div className={`mb-2 text-xs ${output.data?.exit_code === 0 ? 'text-status-ok' : 'text-status-error'}`}>
                                        Exit Code: {output.data?.exit_code}
                                    </div>
                                    {output.data?.stdout && (
                                        <div className="mb-2">
                                            <div className="text-[11px] uppercase opacity-75">stdout</div>
                                            <pre className="whitespace-pre-wrap text-xs">{output.data.stdout}</pre>
                                        </div>
                                    )}
                                    {output.data?.stderr && (
                                        <div>
                                            <div className="text-[11px] uppercase opacity-75">stderr</div>
                                            <pre className="whitespace-pre-wrap text-xs text-status-error">{output.data.stderr}</pre>
                                        </div>
                                    )}
                                </>
                            )}
                        </div>
                    )}
                </div>
            ) : (
                <div className="space-y-4">
                    <div
                        data-testid="catalog-cli-preview"
                        data-terminal-well="true"
                        data-terminal-mono="true"
                        className="vox-terminal-well rounded-lg px-4 py-3 text-xs"
                    >
                        <div className="flex items-center justify-between gap-2">
                            <span className="font-mono text-text-primary">$ vox --help</span>
                            <span className="font-display text-[11px] uppercase tracking-wider text-text-secondary">
                                Guided Command Preview
                            </span>
                        </div>
                    </div>
                    <div className="vox-recessed-tablet flex items-center justify-center rounded-xl border border-dashed border-border-strong p-5 font-display text-sm uppercase tracking-widest text-text-secondary">
                        Select a command or choose a workflow recipe above.
                    </div>
                    <BentoGrid preset="balanced" data-testid="catalog-overview-deck">
                        <BentoCard className="vox-recessed-tablet">
                            <div className="flex items-center justify-between">
                                <span className="vox-roman-accent font-display text-xs tracking-widest uppercase">Guided Command Forms</span>
                                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px]">{commandList.length} commands</span>
                            </div>
                            <p className="mt-1.5 font-sans text-xs leading-relaxed text-text-secondary">
                                Every subcommand in <code>vox-cli</code> compiles its flags, positional arguments, and default values directly into typed form controls.
                            </p>
                        </BentoCard>
                        <BentoCard className="vox-recessed-tablet">
                            <div className="flex items-center justify-between">
                                <span className="vox-roman-accent font-display text-xs tracking-widest uppercase">Destructive Run Gate</span>
                                <span className="vox-roman-chip rounded-lg border px-2 py-0.5 font-sans text-[11px] text-status-ok">Confirm Destructive</span>
                            </div>
                            <p className="mt-1.5 font-sans text-xs leading-relaxed text-text-secondary">
                                Mutating commands require explicit confirmation in <code>ConfirmRunDialog</code> and clear stale approvals when switching commands.
                            </p>
                        </BentoCard>
                    </BentoGrid>
                    {visibleCommands.length > 0 && (
                        <div className="vox-recessed-tablet rounded-xl p-4">
                            <div className="mb-3 flex items-center justify-between">
                                <span className="font-display text-xs tracking-widest text-text-secondary uppercase">Quick-Select Command Matrix</span>
                                <span className="font-sans text-[11px] text-text-muted">Click a card to load its guided arguments</span>
                            </div>
                            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
                                {visibleCommands.slice(0, 9).map((cmd: CommandCatalogEntry) => {
                                    const p = cmd.path.join(' ');
                                    return (
                                        <button
                                            key={`quick-${p}`}
                                            type="button"
                                            onClick={() => handleCommandSelect(cmd.path)}
                                            className="vox-recessed-tablet flex flex-col items-start justify-between rounded-[10px] p-2.5 text-left transition-colors hover:border-border-strong"
                                        >
                                            <div className="flex w-full items-center justify-between gap-1">
                                                <span className="font-display text-xs font-semibold text-text-primary">vox {p}</span>
                                                <span className="vox-roman-chip rounded-lg border px-1.5 py-0.5 font-sans text-[11px] uppercase">
                                                    {cmd.source_group}
                                                </span>
                                            </div>
                                            <div className="mt-1 line-clamp-1 font-sans text-[11px] text-text-secondary">{cmd.about || `Invoke vox ${p}`}</div>
                                            <div className="mt-1.5 flex items-center gap-1.5 font-sans text-[11px] text-text-muted">
                                                <span>{cmd.arguments?.length ?? 0} args</span>
                                                <span>·</span>
                                                <span className="text-status-ok">{cmd.compiled_in ? 'compiled' : 'gated'}</span>
                                            </div>
                                        </button>
                                    );
                                })}
                            </div>
                        </div>
                    )}
                </div>
            )}
        </BentoScrollRegion>
    );

    return (
        <>
            {renderWorkbench ? (
                renderWorkbench({
                    master: masterPane,
                    detail: detailPane,
                    hasActiveDetail: Boolean(currentCommand),
                })
            ) : (
                <div className="flex h-full min-h-0 w-full min-w-0 overflow-hidden rounded-xl border border-border-subtle bg-bg-surface">
                    <div className="flex w-72 shrink-0 flex-col border-r border-border-subtle bg-bg-surface p-4">
                        {masterPane}
                    </div>
                    <div className="flex min-h-0 min-w-0 flex-1 flex-col bg-bg-surface p-6">
                        {detailPane}
                    </div>
                </div>
            )}
            <ConfirmRunDialog
                open={pendingConfirm !== null}
                commandText={`vox ${pendingConfirm?.path.join(' ') ?? ''}`}
                rowId={pendingConfirm?.id ?? ''}
                onCancel={() => setPendingConfirm(null)}
                onConfirm={() => {
                    const p = pendingConfirm;
                    setPendingConfirm(null);
                    if (p) void run(p.path, p.args, true);
                }}
            />
        </>
    );
}
