//! Phase 781: React 19 ecosystem TypeScript `.d.ts` interop matrix test.
//!
//! Exercises `vox_codegen::type_importer::extract_types_from_source` across all 20
//! canonical React 19 ecosystem packages with strict zero-`any` enforcement, plus
//! negative rejection tests for `any`/`unknown` and an end-to-end compile + TS emit
//! check through `vox_compiler::pipeline::run_frontend_str` and `vox_codegen::codegen_ts::generate`.

use vox_codegen::codegen_ts;
use vox_codegen::type_importer::{TypeImportError, TypeImportOutput, extract_types_from_source};

struct PackageFixture {
    pkg_name: &'static str,
    dts_path: &'static str,
    dts: &'static str,
}

fn react19_ecosystem_fixtures() -> [PackageFixture; 20] {
    [
        PackageFixture {
            pkg_name: "@radix-ui/react-dialog",
            dts_path: "node_modules/@radix-ui/react-dialog/dist/index.d.ts",
            dts: r#"
export interface DialogConfig {
    label: string;
    trapFocus?: boolean;
}
export interface DialogProps {
    open: boolean;
    defaultOpen?: boolean;
    label: string;
    title: string;
    size?: 'sm' | 'md' | 'lg';
    modal?: boolean;
    children?: ReactNode;
    onOpenChange: (open: boolean) => void;
    config?: DialogConfig;
}
"#,
        },
        PackageFixture {
            pkg_name: "@radix-ui/react-tooltip",
            dts_path: "node_modules/@radix-ui/react-tooltip/dist/index.d.ts",
            dts: r#"
export interface TooltipOptions {
    readonly id: string;
    delayDuration: number;
    disableHoverableContent?: boolean;
}
export interface TooltipProps {
    open?: boolean;
    side?: 'top' | 'right' | 'bottom' | 'left';
    options: Readonly<TooltipOptions>;
    children?: ReactNode;
    onOpenChange?: (open: boolean) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "@radix-ui/react-popover",
            dts_path: "node_modules/@radix-ui/react-popover/dist/index.d.ts",
            dts: r#"
export interface PopoverContent {
    sideOffset: number;
    align: 'start' | 'center' | 'end';
    avoidCollisions?: boolean;
}
export interface PopoverProps {
    open: boolean;
    content: PropsWithChildren<PopoverContent>;
    overrides?: Partial<PopoverContent>;
    onOpenChange?: (open: boolean) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "@tanstack/react-query",
            dts_path: "node_modules/@tanstack/react-query/build/modern/index.d.ts",
            dts: r#"
export interface QueryClientConfig {
    staleTime: number;
    retry: number;
    refetchOnWindowFocus?: boolean;
}
export interface QueryOptions {
    queryKey: string[];
    enabled?: boolean;
    staleTime?: number;
}
export interface QueryResult {
    isLoading: boolean;
    isError: boolean;
    dataText: Promise<string>;
}
export interface QueryClientProviderProps {
    config: Readonly<QueryClientConfig>;
    children?: ReactNode;
}
export declare function useQuery(options: QueryOptions): QueryResult;
export declare function useMutation(mutationKey: string): QueryResult;
"#,
        },
        PackageFixture {
            pkg_name: "@tanstack/react-table",
            dts_path: "node_modules/@tanstack/react-table/build/lib/index.d.ts",
            dts: r#"
export interface ColumnDef {
    id: string;
    header: string;
    sortable?: boolean;
    meta?: string;
}
export interface TableOptions {
    columns: ReadonlyArray<ColumnDef>;
    columnVisibility?: Record<string, boolean>;
    pageSize?: number;
}
export interface TableState {
    pageIndex: number;
    selectedIds: Array<string>;
}
export interface DataTableProps {
    primaryColumn: Omit<ColumnDef, 'meta'>;
    columns: ReadonlyArray<ColumnDef>;
    options?: Partial<TableOptions>;
    onPageChange: (pageIndex: number) => void;
}
export declare function useReactTable(options: TableOptions): TableState;
"#,
        },
        PackageFixture {
            pkg_name: "@tanstack/react-router",
            dts_path: "node_modules/@tanstack/react-router/dist/esm/index.d.ts",
            dts: r#"
export interface RouterConfig {
    basePath: string;
    defaultPreload?: 'intent' | 'render' | 'viewport';
    trailingSlash?: 'always' | 'never' | 'ignore';
}
export interface LinkProps {
    to: string;
    params?: Record<string, string>;
    replace?: boolean;
    config?: Partial<RouterConfig>;
    children?: ReactNode;
}
export declare function useNavigate(basePath: string): void;
export declare function useRouterState(selectKey: string): string;
"#,
        },
        PackageFixture {
            pkg_name: "@tanstack/react-virtual",
            dts_path: "node_modules/@tanstack/react-virtual/dist/esm/index.d.ts",
            dts: r#"
export interface VirtualizerOptions {
    count: number;
    estimateSize: number;
    overscan?: number;
    horizontal?: boolean;
}
export interface VirtualItem {
    readonly index: number;
    start: number;
    size: number;
}
export interface VirtualListProps {
    items: VirtualItem[];
    options: VirtualizerOptions;
    onScrollOffset?: (offset: number) => void;
}
export declare function useVirtualizer(options: VirtualizerOptions): VirtualItem[];
"#,
        },
        PackageFixture {
            pkg_name: "recharts",
            dts_path: "node_modules/recharts/types/index.d.ts",
            dts: r#"
export interface ChartPoint {
    label: string;
    value: number;
}
export interface ResponsiveContainerProps {
    width: number;
    height: number;
    debounce?: number;
    children?: ReactNode;
}
export interface LineChartProps {
    data: ChartPoint[];
    curveType?: 'monotone' | 'linear' | 'step';
    syncId?: string;
    showGrid?: boolean;
    onSelectLabel?: (activeLabel: string) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "@xyflow/react",
            dts_path: "node_modules/@xyflow/react/dist/esm/index.d.ts",
            dts: r#"
export interface FlowNode {
    id: string;
    label: string;
    x: number;
    y: number;
}
export interface FlowEdge {
    id: string;
    source: string;
    target: string;
    edgeType?: 'bezier' | 'smoothstep' | 'straight';
}
export interface ReactFlowProps {
    nodes: Array<FlowNode>;
    edges: Array<FlowEdge>;
    fitView?: boolean;
    minZoom?: number;
    maxZoom?: number;
    onNodeClick?: (nodeId: string) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "lucide-react",
            dts_path: "node_modules/lucide-react/dist/lucide-react.d.ts",
            dts: r#"
export interface BaseIconAttrs {
    size: number;
    color: string;
    strokeWidth?: number;
    ref?: string;
}
export interface IconProps {
    attrs: Omit<BaseIconAttrs, 'ref'>;
    overrides?: Partial<BaseIconAttrs>;
    absoluteStrokeWidth?: boolean;
}
export declare function createLucideIcon(iconName: string, size: number): ReactNode;
"#,
        },
        PackageFixture {
            pkg_name: "framer-motion",
            dts_path: "node_modules/framer-motion/dist/index.d.ts",
            dts: r#"
export interface MotionConfig {
    duration: number;
    delay?: number;
    reducedMotion?: 'user' | 'always' | 'never';
}
export interface MotionBoxProps {
    layout?: boolean;
    config?: Partial<MotionConfig>;
    defaults?: Readonly<MotionConfig>;
    children?: ReactNode;
    onAnimationComplete?: (definition: string) => void;
}
export interface AnimatePresenceProps {
    mode?: 'wait' | 'sync' | 'popLayout';
    initial?: boolean;
    children?: ReactNode;
}
"#,
        },
        PackageFixture {
            pkg_name: "react-hook-form",
            dts_path: "node_modules/react-hook-form/dist/index.d.ts",
            dts: r#"
export interface FormOptions {
    mode?: 'onBlur' | 'onChange' | 'onSubmit' | 'all';
    reValidateMode?: 'onBlur' | 'onChange' | 'onSubmit';
    shouldFocusError?: boolean;
}
export interface FormState {
    isDirty: boolean;
    isValid: boolean;
    errors: Record<string, string>;
}
export interface FormProviderProps {
    state: PropsWithChildren<FormState>;
    children?: ReactNode;
}
export declare function useForm(options: FormOptions): FormState;
"#,
        },
        PackageFixture {
            pkg_name: "cmdk",
            dts_path: "node_modules/cmdk/dist/index.d.ts",
            dts: r#"
export interface CommandItemConfig {
    label: string;
    keywords?: string[];
    disabled?: boolean;
}
export interface CommandProps {
    value: string;
    shouldFilter?: boolean;
    loop?: boolean;
    itemConfig?: PropsWithChildren<CommandItemConfig>;
    children?: ReactNode;
    onValueChange: (value: string) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "sonner",
            dts_path: "node_modules/sonner/dist/index.d.ts",
            dts: r#"
export interface ToastOptions {
    duration?: number;
    dismissible?: boolean;
    description?: string;
}
export interface ToasterProps {
    position?: 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';
    theme?: 'light' | 'dark' | 'system';
    richColors?: boolean;
    visibleToasts?: number;
    toastOptions?: Readonly<ToastOptions>;
}
export declare function toast(message: string, options?: ToastOptions): string;
"#,
        },
        PackageFixture {
            pkg_name: "zustand",
            dts_path: "node_modules/zustand/esm/index.d.ts",
            dts: r#"
export interface StoreConfig {
    name: string;
    persist?: boolean;
    initialState?: Record<string, string>;
}
export interface StoreSnapshot {
    version: number;
    hydrated: boolean;
    onKeyChange?: (key: string) => void;
}
export declare function createStore(config: Partial<StoreConfig>): StoreSnapshot;
export declare function useStore(name: string): StoreSnapshot;
"#,
        },
        PackageFixture {
            pkg_name: "@monaco-editor/react",
            dts_path: "node_modules/@monaco-editor/react/dist/index.d.ts",
            dts: r#"
export interface EditorOptions {
    readOnly?: boolean;
    fontSize?: number;
    tabSize?: number;
    model?: string;
}
export interface EditorProps {
    value: string;
    language: string;
    theme?: 'vs-dark' | 'vs' | 'hc-black';
    height?: string;
    options?: Omit<EditorOptions, 'model'>;
    overrides?: Partial<EditorOptions>;
    onChange?: (value: string) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "@uiw/react-codemirror",
            dts_path: "node_modules/@uiw/react-codemirror/esm/index.d.ts",
            dts: r#"
export interface CodeMirrorConfig {
    lineWrapping?: boolean;
    indentWithTab?: boolean;
    extensions?: string[];
}
export interface CodeMirrorProps {
    value: string;
    theme?: 'light' | 'dark' | 'none';
    editable?: boolean;
    config?: Readonly<CodeMirrorConfig>;
    onChange?: (value: string) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "vaul",
            dts_path: "node_modules/vaul/dist/index.d.ts",
            dts: r#"
export interface DrawerContentConfig {
    snapThreshold: number;
    dismissible?: boolean;
}
export interface DrawerProps {
    open: boolean;
    direction?: 'top' | 'bottom' | 'left' | 'right';
    shouldScaleBackground?: boolean;
    content?: PropsWithChildren<DrawerContentConfig>;
    onOpenChange: (open: boolean) => void;
}
"#,
        },
        PackageFixture {
            pkg_name: "embla-carousel-react",
            dts_path: "node_modules/embla-carousel-react/esm/index.d.ts",
            dts: r#"
export interface EmblaOptions {
    align?: 'start' | 'center' | 'end';
    axis?: 'x' | 'y';
    loop?: boolean;
    dragFree?: boolean;
}
export interface CarouselApi {
    selectedScrollSnap: number;
    canScrollPrev: boolean;
    canScrollNext: boolean;
}
export interface CarouselProps {
    options?: Partial<EmblaOptions>;
    onSlideChange?: (index: number) => void;
    children?: ReactNode;
}
export declare function useEmblaCarousel(options?: EmblaOptions): CarouselApi;
"#,
        },
        PackageFixture {
            pkg_name: "react-day-picker",
            dts_path: "node_modules/react-day-picker/dist/index.d.ts",
            dts: r#"
export interface DayPickerModifiers {
    disabled?: boolean;
    selected?: boolean;
    today?: boolean;
}
export interface DayPickerProps {
    mode: 'single' | 'multiple' | 'range';
    selectedIso?: string;
    numberOfMonths?: number;
    showOutsideDays?: boolean;
    modifiers?: Partial<DayPickerModifiers>;
    children?: ReactNode;
    onSelectDate?: (dateIso: string) => void;
}
"#,
        },
    ]
}

fn contains_forbidden_any_or_unknown(text: &str) -> bool {
    text.contains("any") || text.contains("unknown")
}

fn assert_clean_extraction(pkg_name: &str, out: &TypeImportOutput) {
    assert_eq!(out.module_spec, pkg_name, "module_spec mismatch");
    assert!(
        !out.components.is_empty() || !out.functions.is_empty(),
        "package `{pkg_name}` must export at least one imported component or function"
    );
    assert!(
        !contains_forbidden_any_or_unknown(&out.vox_source),
        "package `{pkg_name}` leaked any/unknown in vox_source:\n{}",
        out.vox_source
    );
    assert!(
        !contains_forbidden_any_or_unknown(&out.vox_types_json),
        "package `{pkg_name}` leaked any/unknown in vox_types_json:\n{}",
        out.vox_types_json
    );
}

#[test]
fn react19_ecosystem_20_packages_extract_with_zero_any() {
    let fixtures = react19_ecosystem_fixtures();
    assert_eq!(fixtures.len(), 20);

    for fixture in &fixtures {
        let out = extract_types_from_source(fixture.dts, fixture.dts_path, Some(fixture.pkg_name))
            .unwrap_or_else(|errs| {
                panic!(
                    "expected `{}` to extract cleanly, got errors: {errs:#?}",
                    fixture.pkg_name
                )
            });
        assert_clean_extraction(fixture.pkg_name, &out);
    }
}

#[test]
fn rejects_explicit_any_and_unknown_props_and_params() {
    let any_prop_dts = r#"
export interface UnsafeDialogProps {
    title: string;
    payload: any;
}
"#;
    let err_any: Vec<TypeImportError> =
        extract_types_from_source(any_prop_dts, "UnsafeDialog.d.ts", Some("unsafe-pkg"))
            .expect_err("explicit `any` prop must fail fast");
    assert!(
        err_any
            .iter()
            .any(|e| e.code == "vox/import-types/forbidden-any"),
        "expected forbidden-any error for `any` prop, got: {err_any:#?}"
    );

    let unknown_prop_dts = r#"
export interface UnsafeTooltipProps {
    label: string;
    metadata: unknown;
}
"#;
    let err_unknown: Vec<TypeImportError> =
        extract_types_from_source(unknown_prop_dts, "UnsafeTooltip.d.ts", Some("unsafe-pkg"))
            .expect_err("explicit `unknown` prop must fail fast");
    assert!(
        err_unknown
            .iter()
            .any(|e| e.code == "vox/import-types/forbidden-any"),
        "expected forbidden-any error for `unknown` prop, got: {err_unknown:#?}"
    );

    let any_fn_dts = r#"
export declare function useUnsafeStore(selector: any): string;
export declare function readUnknown(input: unknown): string;
"#;
    let err_fn: Vec<TypeImportError> =
        extract_types_from_source(any_fn_dts, "unsafe.d.ts", Some("unsafe-pkg"))
            .expect_err("explicit `any`/`unknown` function params must fail fast");
    assert!(
        err_fn
            .iter()
            .filter(|e| e.code == "vox/import-types/forbidden-any")
            .count()
            >= 2,
        "expected forbidden-any errors for both params, got: {err_fn:#?}"
    );
}

#[test]
fn react19_generated_wrapper_compiles_and_emits_ts() {
    let fixtures = react19_ecosystem_fixtures();
    let dialog_fixture = fixtures
        .iter()
        .find(|f| f.pkg_name == "@radix-ui/react-dialog")
        .expect("dialog fixture present");

    let out = extract_types_from_source(
        dialog_fixture.dts,
        dialog_fixture.dts_path,
        Some(dialog_fixture.pkg_name),
    )
    .expect("dialog fixture extracts cleanly");
    assert_clean_extraction(dialog_fixture.pkg_name, &out);

    let wrapped = format!(
        "{}\ncomponent DialogHost() {{\n    state is_open: bool = false\n    view: column() {{\n        Dialog(open={{is_open}}, label=\"Settings\", title=\"Settings\", size=\"md\", onOpenChange={{fn(v: bool) {{ is_open = v }}}})\n    }}\n}}\n",
        out.vox_source
    );

    let frontend = vox_compiler::pipeline::run_frontend_str(&wrapped, "DialogHost.vox")
        .expect("run_frontend_str should succeed");
    assert!(
        !frontend.has_errors(),
        "expected zero frontend diagnostics, got:\n{:#?}\nsource:\n{wrapped}",
        frontend.diagnostics
    );

    let ts_out = codegen_ts::generate(&frontend.hir).expect("codegen_ts::generate should succeed");
    let host_tsx = ts_out
        .files
        .iter()
        .find(|(path, _)| path == "DialogHost.tsx")
        .map(|(_, content)| content.as_str())
        .expect("expected DialogHost.tsx in codegen output");

    assert!(
        host_tsx.contains("import { Dialog } from \"@radix-ui/react-dialog\";"),
        "expected named import for Dialog in DialogHost.tsx:\n{host_tsx}"
    );
    assert!(
        host_tsx.contains("<Dialog"),
        "expected JSX usage of <Dialog> in DialogHost.tsx:\n{host_tsx}"
    );
    assert!(
        !host_tsx.contains(": any"),
        "generated DialogHost.tsx must not emit `: any`:\n{host_tsx}"
    );
}
